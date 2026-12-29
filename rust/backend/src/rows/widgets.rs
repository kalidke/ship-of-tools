//! The widgets of a session's folder (rows' contract, Widgets): each is a small JSON file, `.sot-widgets/<name>.json` in the
//! folder, and whoever writes the file sets it. The daemon reads the folders of its running sessions while a window is
//! connected and tells a change; it writes nothing there and keeps nothing but what it last read.

mod ends;

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use sot_protocol::{SessionWidgets, Widget, WidgetForm, WidgetState, MAX_WIDGETS};
use tokio::sync::broadcast;

use super::{Workspace, WorkspaceChanged, Workspaces};
use crate::files::tree::{FilesMode, ID_PREFIX};
use crate::pages::site::verbs::{NoWidget, WidgetFile};
use ends::Ends;

/// Between two looks. A look and no watch: a job may write from another computer, whose writes no watch here hears.
const EVERY: Duration = Duration::from_secs(2);
/// From a change told to the next look, so a job that writes all the time makes a window list this computer once in 3 s.
const AFTER_A_CHANGE: Duration = Duration::from_secs(3);
/// How long a look waits for its folders. One that has not answered by then holds a thread of its own and nothing else.
const ANSWER: Duration = Duration::from_secs(1);

/// A file last changed this long ago is taken for one whose next change will show in its times, whatever clock its drive has.
const SETTLED: Duration = Duration::from_secs(10);

const FOLDER: &str = ".sot-widgets";
/// A larger file is no widget. It holds about 50,000 points of a job that writes all it has, of which the last are kept.
const MAX_BYTES: u64 = 1024 * 1024;
/// The entries of a folder looked at, in the system's order; past them a file is not seen.
const MAX_ENTRIES: usize = 4096;
/// A widget whose file was written within this is taken for one of a job that runs, and comes before the others.
const RUNS: Duration = Duration::from_secs(sot_protocol::WIDGET_RUNS_SECS);
/// The files past those that are shown which are read as well, the last written first, for one that waits for its person.
const LOOKED_THROUGH: usize = 64;
/// A widget whose file was last written longer ago is not shown, but for one that waits for its person.
const SHOWN_FOR: Duration = Duration::from_secs(24 * 3600);

/// The widgets of the folder `files` stands on, by name: the first [`MAX_WIDGETS`] files that are one, those written within
/// [`RUNS`] before the others and each part by name, so that the same ones show while their jobs run, whichever wrote last. Before them all
/// come those that wait for their person, however long ago they were written: a job that waits writes nothing.
/// `kept` is the folder's files as they last read (`read_widget`); one that is there no more is forgotten.
fn read_folder(files: &FilesMode, kept: &mut Kept) -> Vec<Widget> {
    let now = SystemTime::now();
    let within = |at: SystemTime, bound: Duration| now.duration_since(at).map_or(true, |age| age < bound);
    let shown = |at: SystemTime| within(at, SHOWN_FOR);
    let list = || files.node_id_to_path_confined(&format!("{ID_PREFIX}{FOLDER}")).and_then(|dir| Ok(std::fs::read_dir(dir)?));
    // On a network drive the system goes on saying for half a minute and more that a folder another computer has made is not
    // there, until the folder it stands in is opened (seen on NFS 4.2: 21 s, and 1 s with it).
    let listed = list().or_else(|_| std::fs::read_dir(files.root_path()).map_err(Into::into).and_then(|_| list()));
    let mut files_there: Vec<(SystemTime, String)> = listed
        .into_iter()
        .flatten()
        .take(MAX_ENTRIES)
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?.strip_suffix(".json")?.to_string();
            let at = std::fs::metadata(entry.path()).ok()?.modified().ok()?;
            (!name.is_empty() && !name.starts_with('.')).then_some((at, name))
        })
        .collect();
    files_there.sort_unstable_by(|a, b| b.cmp(a));
    kept.retain(|name, _| files_there.iter().any(|(_, there)| there == name));
    let mut found: Vec<(bool, &str)> = files_there.iter().filter(|(at, _)| shown(*at)).map(|(at, name)| (!within(*at, RUNS), name.as_str())).collect();
    found.sort_unstable();
    let widgets: Vec<Widget> = found
        .iter()
        .filter_map(|(_, name)| read_widget(files, name, kept))
        .filter(|widget| shown(UNIX_EPOCH + Duration::from_secs(widget.at)))
        .take(MAX_WIDGETS)
        .collect();
    let others: Vec<&str> = files_there.iter().map(|(_, name)| name.as_str()).filter(|name| !widgets.iter().any(|widget| widget.name == *name)).take(LOOKED_THROUGH).collect();
    let waits = |widget: &Widget| widget.state == Some(WidgetState::Asks);
    let others: Vec<Widget> = others.into_iter().filter_map(|name| read_widget(files, name, kept)).filter(waits).collect();
    let (mut widgets, others): (Vec<Widget>, Vec<Widget>) = others.into_iter().chain(widgets).partition(waits);
    widgets.sort_by(|a, b| a.name.cmp(&b.name));
    widgets.extend(others);
    widgets.truncate(MAX_WIDGETS);
    widgets.sort_by(|a, b| a.name.cmp(&b.name));
    widgets
}

/// What tells one state of a file from another: its length, and its last write and last change in Unix milliseconds. A file put in the
/// place of another keeps its own last write, however old, and is changed by the move; Windows tells of no change but the write.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    bytes: u64,
    written: u64,
    changed: u64,
}

impl Stamp {
    fn of(file: &std::fs::Metadata) -> Self {
        let written = file.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |at| at.as_millis() as u64);
        #[cfg(unix)]
        let changed = {
            use std::os::unix::fs::MetadataExt;
            (file.ctime().max(0) as u64 * 1000 + file.ctime_nsec().max(0) as u64 / 1_000_000).max(written)
        };
        #[cfg(not(unix))]
        let changed = written;
        Self { bytes: file.len(), written, changed }
    }
}

/// A file as it last read: the widget it is, or none, and its stamp, by which the next look knows it again unread. No stamp of one that
/// was changed within [`SETTLED`], which could be written again and have the same.
#[derive(Clone)]
struct Last {
    stamp: Option<Stamp>,
    widget: Option<Widget>,
}

/// The files of one folder as they last read, by their widgets' names.
type Kept = HashMap<String, Last>;

/// The widget of the file `<name>.json`, or none: a file outside the folder (a link's target counts), a larger one than
/// [`MAX_BYTES`], or one that reads and is no widget. It is opened at each look, which has a network drive say how it stands now, and read
/// only where it is not as it was. A file that does not read, or is no JSON, is taken for one caught in a write: what it last was stands.
fn read_widget(files: &FilesMode, name: &str, kept: &mut Kept) -> Option<Widget> {
    let opened = open_file(files, name)?;
    let last = kept.get(name);
    if let Ok((stamp, file)) = opened {
        if last.is_none_or(|last| last.stamp != Some(stamp)) {
            if let Some(json) = json_in(file) {
                let settled = unix_now_ms().saturating_sub(stamp.changed) >= SETTLED.as_millis() as u64;
                let widget = widget_of(name, stamp, json);
                kept.insert(name.to_string(), Last { stamp: settled.then_some(stamp), widget });
            }
        }
    }
    placed(files, kept.get(name)?.widget.clone()?)
}

/// The file `<name>.json`, open, and how it stands; none where it is outside the folder.
fn open_file(files: &FilesMode, name: &str) -> Option<std::io::Result<(Stamp, std::fs::File)>> {
    let path = files.node_id_to_path_confined(&format!("{ID_PREFIX}{FOLDER}/{name}.json")).ok()?;
    Some(sot_platform::host::open_regular(&path).and_then(|file| Ok((Stamp::of(&file.metadata()?), file))))
}

/// What an open file holds: none where it does not read or is no JSON, and `null` past [`MAX_BYTES`].
fn json_in(file: std::fs::File) -> Option<Value> {
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return Some(Value::Null);
    }
    let text = std::str::from_utf8(&bytes).ok()?.trim_start_matches('\u{feff}');
    serde_json::from_str(text).or_else(|_| serde_json::from_str(&null_for_nan(text))).ok()
}

fn unix_now_ms() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |now| now.as_millis() as u64)
}

/// The widget that `json` is, which the file `<name>.json` holds as it stands at `stamp`, or none. What it names in the folder is not
/// looked at (`placed`).
fn widget_of(name: &str, stamp: Stamp, json: Value) -> Option<Widget> {
    let Value::Object(mut members) = json else { return None };
    members.insert("name".into(), name.into());
    members.insert("at".into(), (stamp.written / 1000).into());
    // what the daemon alone says of a widget
    for own in ["ends", "made"] { members.remove(own); }
    // the ready-made page `training` says how far it is in its data
    if members.get("page").is_some_and(|page| page == "training") && !members.contains_key("value") {
        let said: Vec<_> = [("value", "epoch"), ("of", "epochs")].into_iter().filter_map(|(to, from)| Some((to.to_string(), members.get("data")?.get(from)?.clone()))).collect();
        members.extend(said);
    }
    let mut widget = serde_json::from_value::<Widget>(Value::Object(members)).ok()?.bounded()?;
    widget.made = widget.page.is_some().then_some(stamp.changed);
    Some(widget)
}

/// The widget with the picture and the page it names as they are in the folder now, or none where the picture is no file for it. A page that
/// is none is left out, and with it a widget that has nothing else. A page of the folder is made anew by each change of its data or of itself.
fn placed(files: &FilesMode, mut widget: Widget) -> Option<Widget> {
    if let WidgetForm::Image { file } = &mut widget.form {
        *file = inside(files, file, &["png", "jpg", "jpeg", "svg"])?;
    }
    if let Some(named) = widget.page.take_if(|page| !sot_protocol::is_ready_page(page)) {
        widget.page = inside(files, &named, &["html"]);
        let written = widget.page.as_ref().and_then(|page| std::fs::metadata(files.root_path().join(page)).ok());
        widget.made = widget.made.max(written.map(|of| Stamp::of(&of).changed)).filter(|_| widget.page.is_some());
    }
    Some(widget).filter(|widget| widget.form != WidgetForm::Page || widget.page.is_some())
}

/// The path of the file a widget names, from the folder, with `/`: of one of `kinds` by its name, and inside the folder with every
/// link followed. The file need not be there yet.
fn inside(files: &FilesMode, file: &str, kinds: &[&str]) -> Option<String> {
    let path = files.node_id_to_path_confined(&format!("{ID_PREFIX}{file}")).ok()?;
    let kind = path.extension()?.to_str()?.to_ascii_lowercase();
    if !kinds.contains(&kind.as_str()) {
        return None;
    }
    Some(files.path_to_node_id(&path)?.strip_prefix(ID_PREFIX)?.to_string())
}

/// The sessions that have widgets, for the release's Widgets page: the running rows of this daemon, whose computer is `host`, in the order
/// of their slugs, then `others`, those of other computers as the page's window told them; and the one the window shows, `shown` (its
/// computer and its row's id, with a `/` between), whether or not it has any, since its project stands first.
/// `agents` is the registry's, for each session's own work state.
pub(crate) fn sessions(rows: &[Arc<Workspace>], agents: Option<&Value>, host: &str, others: Vec<SessionWidgets>, shown: &str) -> Vec<SessionWidgets> {
    let own = rows.iter().map(|row| SessionWidgets {
        host: host.into(), row: row.workspace_id.clone(), handle: super::handle::bound_handle(row, rows),
        name: if row.label.is_empty() { row.slug.clone() } else { row.label.clone() }, state: super::work_state::shown_of(row, rows, agents, host).state, widgets: row.widgets(),
        project: row.project(), group: None,
    });
    let mut out: Vec<SessionWidgets> = own.chain(others.into_iter().filter(|other| other.host != host)).filter(|row| !row.widgets.is_empty() || shown == format!("{}/{}", row.host, row.row)).collect();
    sot_protocol::fit_widgets(&mut out.iter_mut().map(|row| &mut row.widgets).collect::<Vec<_>>());
    out
}

/// The widget `name` that the running row `row` shows, whole and read now: with its file's `data`, which no list carries, and where the picture
/// of its small card, or for its full card (`page`) the page of the folder it names stands, its path from there with every link followed. A folder that has not answered the look that is
/// out for longer than a look waits is not asked a second time. Blocks.
pub(crate) fn whole(rows: &[Arc<Workspace>], row: &str, name: &str, page: bool) -> Result<WidgetFile, NoWidget> {
    let row = rows.iter().find(|ws| ws.workspace_id == row).filter(|ws| ws.widgets().iter().any(|widget| widget.name == name)).ok_or(NoWidget::NotShown)?;
    if row.held_widgets().asked.is_some_and(|since| since.elapsed() > ANSWER) {
        return Err(NoWidget::FolderOut);
    }
    let files = row.files_mode().map_err(|_| NoWidget::NotShown)?;
    let (stamp, file) = open_file(&files, name).ok_or(NoWidget::NotShown)?.map_err(|_| NoWidget::InAWrite)?;
    let json = json_in(file).ok_or(NoWidget::InAWrite)?;
    given(row, &files, name, page, stamp, json).ok_or(NoWidget::NotShown)
}

fn given(row: &Workspace, files: &FilesMode, name: &str, page: bool, stamp: Stamp, json: Value) -> Option<WidgetFile> {
    let data = json.get("data").filter(|data| data.is_object()).cloned().unwrap_or_else(|| serde_json::json!({}));
    let widget = placed(files, widget_of(name, stamp, json)?)?;
    let named = match &widget.form {
        _ if page => widget.page.as_ref().filter(|page| !sot_protocol::is_ready_page(page)),
        WidgetForm::Image { file } => Some(file),
        _ => None,
    };
    let file = match named {
        Some(file) => {
            let path = files.node_id_to_path_confined(&format!("{ID_PREFIX}{file}")).ok()?;
            // one that is not there yet is named as it is written
            let path = path.canonicalize().unwrap_or(path);
            Some(files.path_to_node_id(&path)?.strip_prefix(ID_PREFIX)?.to_string())
        }
        None => None,
    };
    Some(WidgetFile { widget, data, root: row.project_root.clone(), file })
}

/// `text` with `null` for each bare word that a program prints for a number that is not finite (`NaN`, `Inf`, `-Infinity`, in
/// any case), which JSON does not have: a training loss may be one, and the rest of the widget is still true.
fn null_for_nan(text: &str) -> String {
    const WORDS: [&str; 6] = ["nan", "-nan", "infinity", "-infinity", "inf", "-inf"];
    let (mut out, mut rest, mut quoted) = (String::with_capacity(text.len()), text, false);
    while let Some(c) = rest.chars().next() {
        let word = WORDS.iter().find(|word| !quoted && rest.get(..word.len()).is_some_and(|head| head.eq_ignore_ascii_case(word)));
        // An escaped character inside a string goes with its backslash, so an escaped quote ends nothing.
        let len = match word {
            Some(word) => word.len(),
            None if quoted && c == '\\' => rest.chars().take(2).map(char::len_utf8).sum(),
            None => c.len_utf8(),
        };
        out.push_str(if word.is_some() { "null" } else { &rest[..len] });
        quoted ^= c == '"';
        rest = &rest[len..];
    }
    out
}

impl Workspace {
    /// The widgets of this row's folder as last read, by name, while a session runs in the row.
    pub(crate) fn widgets(&self) -> Vec<Widget> {
        if self.observed_ready_run().is_none() {
            return Vec::new();
        }
        self.held_widgets().widgets.clone()
    }

    fn held_widgets(&self) -> MutexGuard<'_, Held> {
        self.widgets.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// What a row holds of its folder: the widgets as last read, how its running bars have moved, and since when a look at it is out.
#[derive(Default)]
pub(crate) struct Held {
    widgets: Vec<Widget>,
    ends: Ends,
    asked: Option<Instant>,
}

impl Held {
    #[cfg(test)]
    pub(crate) fn of(widgets: Vec<Widget>) -> Self {
        Held { widgets, ..Held::default() }
    }

    fn put(&mut self, mut widgets: Vec<Widget>) {
        self.asked = None;
        self.ends.tell(&mut widgets, UNIX_EPOCH.elapsed().map_or(0, |now| now.as_secs()));
        self.widgets = widgets;
    }
}

/// A folder and the running rows that stand in it: two sessions of one folder show the same widgets, read once.
struct Folder {
    root: PathBuf,
    rows: Vec<Arc<Workspace>>,
}

/// The folders a look has still to read, those being read, and the files of the others as they last read.
#[derive(Default)]
struct Turn {
    waiting: Vec<Folder>,
    out: HashSet<PathBuf>,
    kept: HashMap<PathBuf, Kept>,
}

#[derive(Clone, Default)]
struct Looks(Arc<Mutex<Turn>>);

impl Looks {
    fn turn(&self) -> MutexGuard<'_, Turn> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Reads the folder of every running row of `rows` into those rows, on one blocking thread, and returns when it is done or
    /// after [`ANSWER`]. A folder still out from an earlier look is passed over; its thread goes on with what waits once the
    /// folder answers, so there is one thread and one more for each folder that does not.
    async fn look(&self, rows: &[Arc<Workspace>]) {
        let mut folders: Vec<Folder> = Vec::new();
        for row in rows.iter().filter(|row| row.observed_ready_run().is_some()) {
            match folders.iter_mut().find(|folder| folder.root == row.project_root) {
                Some(folder) => folder.rows.push(row.clone()),
                None => folders.push(Folder { root: row.project_root.clone(), rows: vec![row.clone()] }),
            }
        }
        {
            let mut turn = self.turn();
            turn.kept.retain(|root, _| folders.iter().any(|folder| folder.root == *root));
            folders.retain(|folder| !turn.out.contains(&folder.root));
            turn.waiting = folders;
        }
        let looks = self.clone();
        let _ = tokio::time::timeout(ANSWER, tokio::task::spawn_blocking(move || looks.read_all())).await;
    }

    fn read_all(&self) {
        loop {
            let (folder, mut kept) = {
                let mut turn = self.turn();
                let Some(folder) = turn.waiting.pop() else { return };
                turn.out.insert(folder.root.clone());
                let kept = turn.kept.remove(&folder.root).unwrap_or_default();
                (folder, kept)
            };
            for row in &folder.rows {
                row.held_widgets().asked = Some(Instant::now());
            }
            sot_platform::hold_point!("rows.widgets.folder", folder.root.display());
            let widgets = folder.rows[0].files_mode().map(|files| read_folder(&files, &mut kept)).unwrap_or_default();
            for row in &folder.rows {
                row.held_widgets().put(widgets.clone());
            }
            let mut turn = self.turn();
            turn.out.remove(&folder.root);
            turn.kept.insert(folder.root, kept);
        }
    }
}

/// What a window is told a change of: the widgets of each of `rows` that has any.
fn shown(rows: &[Arc<Workspace>]) -> Vec<(String, Vec<Widget>)> {
    rows.iter().map(|row| (row.workspace_id.clone(), row.widgets())).filter(|(_, widgets)| !widgets.is_empty()).collect()
}

/// The looks; runs forever. While `asked` says that no window is connected nothing is read. A change is told as the
/// work-state poll tells one (`workspace.changed`, action `agent_state`), so a window lists this computer again.
pub(crate) async fn run(workspaces: Workspaces, tx: broadcast::Sender<WorkspaceChanged>, asked: impl Fn() -> bool) {
    let looks = Looks::default();
    let mut told = Vec::new();
    loop {
        let mut wait = EVERY;
        if asked() {
            let rows = workspaces.list();
            looks.look(&rows).await;
            let now = shown(&rows);
            if now != told {
                let _ = tx.send(WorkspaceChanged { action: "agent_state".into(), slug: String::new(), workspace_id: String::new() });
                (told, wait) = (now, AFTER_A_CHANGE);
            }
        }
        tokio::time::sleep(wait).await;
    }
}

#[cfg(test)]
#[path = "widgets_tests.rs"]
mod tests;
