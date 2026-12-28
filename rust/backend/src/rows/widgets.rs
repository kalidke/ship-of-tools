//! The widgets of a session's folder (rows' contract, Widgets): each is a small JSON file, `.sot-widgets/<name>.json` in the
//! folder, and whoever writes the file sets it. The daemon reads the folders of its running sessions while a window is
//! connected and tells a change; it writes nothing there and keeps nothing but what it last read.

mod ends;

use std::collections::HashSet;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use sot_protocol::{DeclaredSession, Widget, WidgetForm, MAX_WIDGETS};
use tokio::sync::broadcast;

use super::{Workspace, WorkspaceChanged, Workspaces};
use crate::files::tree::{FilesMode, ID_PREFIX};
use crate::pages::site::verbs::{WidgetFile, WidgetRow};
use ends::Ends;

/// Between two looks. A look and no watch: a job may write from another computer, whose writes no watch here hears.
const EVERY: Duration = Duration::from_secs(2);
/// From a change told to the next look, so a job that writes all the time makes a window list this computer once in 3 s.
const AFTER_A_CHANGE: Duration = Duration::from_secs(3);
/// How long a look waits for its folders. One that has not answered by then holds a thread of its own and nothing else.
const ANSWER: Duration = Duration::from_secs(1);

const FOLDER: &str = ".sot-widgets";
/// A larger file is no widget. It holds about 50,000 points of a job that writes all it has, of which the last are kept.
const MAX_BYTES: u64 = 1024 * 1024;
/// The entries of a folder looked at, in the system's order; past them a file is not seen.
const MAX_ENTRIES: usize = 4096;
/// A widget whose file was written within this is taken for one of a job that runs, and comes before the others.
const RUNS: Duration = Duration::from_secs(sot_protocol::WIDGET_RUNS_SECS);
/// A widget whose file was last written longer ago is not shown.
const SHOWN_FOR: Duration = Duration::from_secs(24 * 3600);

/// The widgets of the folder `files` stands on, by name: the first [`MAX_WIDGETS`] files that are one, those written within
/// [`RUNS`] before the others and each part by name, so that the same ones show while their jobs run, whichever wrote last.
/// `before` is what the folder's last read gave; a widget of it stands while its file does not read, as in the middle of a write.
fn read_folder(files: &FilesMode, before: &[Widget]) -> Vec<Widget> {
    let now = SystemTime::now();
    let within = |at: SystemTime, bound: Duration| now.duration_since(at).map_or(true, |age| age < bound);
    let shown = |at: SystemTime| within(at, SHOWN_FOR);
    let list = || files.node_id_to_path_confined(&format!("{ID_PREFIX}{FOLDER}")).and_then(|dir| Ok(std::fs::read_dir(dir)?));
    // On a network drive the system goes on saying for half a minute and more that a folder another computer has made is not
    // there, until the folder it stands in is opened (seen on NFS 4.2: 21 s, and 1 s with it).
    let listed = list().or_else(|_| std::fs::read_dir(files.root_path()).map_err(Into::into).and_then(|_| list()));
    let mut found: Vec<(bool, String)> = listed
        .into_iter()
        .flatten()
        .take(MAX_ENTRIES)
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?.strip_suffix(".json")?.to_string();
            let at = std::fs::metadata(entry.path()).ok()?.modified().ok()?;
            (!name.is_empty() && !name.starts_with('.') && shown(at)).then(|| (!within(at, RUNS), name))
        })
        .collect();
    found.sort_unstable();
    let mut widgets: Vec<Widget> = found
        .iter()
        .filter_map(|(_, name)| read_widget(files, name, before))
        .filter(|widget| shown(UNIX_EPOCH + Duration::from_secs(widget.at)))
        .take(MAX_WIDGETS)
        .collect();
    widgets.sort_by(|a, b| a.name.cmp(&b.name));
    widgets
}

/// The widget of the file `<name>.json`, or none: a file outside the folder (a link's target counts), a larger one than
/// [`MAX_BYTES`], or one that reads and is no widget. A file that does not read, or is no JSON, is taken for one caught in a
/// write: the widget `before` had under its name stands.
fn read_widget(files: &FilesMode, name: &str, before: &[Widget]) -> Option<Widget> {
    match read_file(files, name)? {
        Some((at, json)) => widget_of(files, name, at, json),
        None => before.iter().find(|widget| widget.name == name).cloned(),
    }
}

/// What the file `<name>.json` holds and the Unix second of its last write: `None` for a file outside the folder, `Some(None)` for
/// one that does not read or is no JSON, and `null` for one past [`MAX_BYTES`].
fn read_file(files: &FilesMode, name: &str) -> Option<Option<(u64, Value)>> {
    let path = files.node_id_to_path_confined(&format!("{ID_PREFIX}{FOLDER}/{name}.json")).ok()?;
    let read = || -> std::io::Result<(u64, Vec<u8>)> {
        let file = sot_platform::host::open_regular(&path)?;
        let at = file.metadata()?.modified()?.duration_since(UNIX_EPOCH).map_or(0, |at| at.as_secs());
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        Ok((at, bytes))
    };
    Some(read().ok().and_then(|(at, bytes)| {
        if bytes.len() as u64 > MAX_BYTES {
            return Some((at, Value::Null));
        }
        let text = std::str::from_utf8(&bytes).ok()?.trim_start_matches('\u{feff}');
        serde_json::from_str(text).or_else(|_| serde_json::from_str(&null_for_nan(text))).ok().map(|json| (at, json))
    }))
}

/// The widget that `json` is, which the file `<name>.json` held at the Unix second `at`, or none.
fn widget_of(files: &FilesMode, name: &str, at: u64, json: Value) -> Option<Widget> {
    let Value::Object(mut members) = json else { return None };
    members.insert("name".into(), name.into());
    members.insert("at".into(), at.into());
    // what the daemon alone says of a widget
    for own in ["ends", "made"] { members.remove(own); }
    let mut widget = serde_json::from_value::<Widget>(Value::Object(members)).ok()?.bounded()?;
    match &mut widget.form {
        WidgetForm::Image { file } => *file = inside(files, file, &["png", "jpg", "jpeg", "svg"])?,
        WidgetForm::Page { page, made, .. } if !sot_protocol::is_ready_page(page) => {
            *page = inside(files, page, &["html"])?;
            let written = std::fs::metadata(files.root_path().join(&*page)).and_then(|m| m.modified());
            *made = written.ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map(|at| at.as_millis() as u64);
        }
        _ => {}
    }
    Some(widget)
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

/// The sessions that have widgets, for the release's Widgets page: the running rows of this daemon in the order of their slugs, then
/// those of other computers as a connected window declared them, which have no row here.
pub(crate) fn sessions(rows: &[Arc<Workspace>], host: &str, declared: &[(String, DeclaredSession)]) -> Vec<WidgetRow> {
    let mut out: Vec<WidgetRow> = rows
        .iter()
        .map(|row| WidgetRow {
            row: row.workspace_id.clone(), handle: super::handle::bound_handle(row, rows), host: host.into(), name: if row.label.is_empty() { row.slug.clone() } else { row.label.clone() },
            widgets: row.widgets(),
        })
        .collect();
    for (computer, session) in declared {
        if !out.iter().any(|seen| seen.handle == session.handle) {
            out.push(WidgetRow {
                row: String::new(), handle: session.handle.clone(), host: computer.clone(), name: session.handle.clone(), widgets: session.widgets.clone(),
            });
        }
    }
    out.retain(|row| !row.widgets.is_empty());
    sot_protocol::fit_widgets(&mut out.iter_mut().map(|row| &mut row.widgets).collect::<Vec<_>>());
    out
}

/// The widget `name` that the running row `row` shows, whole and read now: with its file's `data`, which no list carries, and where the picture
/// or the page of the folder it names stands, its path from there with every link followed. Blocks.
pub(crate) fn whole(rows: &[Arc<Workspace>], row: &str, name: &str) -> Option<WidgetFile> {
    let row = rows.iter().find(|ws| ws.workspace_id == row).filter(|ws| ws.widgets().iter().any(|widget| widget.name == name))?;
    let files = row.files_mode().ok()?;
    let (at, mut json) = read_file(&files, name)??;
    let data = json.get_mut("data").map(Value::take).filter(Value::is_object).unwrap_or_else(|| serde_json::json!({}));
    let widget = widget_of(&files, name, at, json)?;
    let named = match &widget.form {
        WidgetForm::Image { file } => Some(file),
        WidgetForm::Page { page, .. } if !sot_protocol::is_ready_page(page) => Some(page),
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

/// What a row holds of its folder: the widgets as last read, and how its running bars have moved.
#[derive(Default)]
pub(crate) struct Held {
    widgets: Vec<Widget>,
    ends: Ends,
}

impl Held {
    fn put(&mut self, mut widgets: Vec<Widget>) {
        self.ends.tell(&mut widgets, UNIX_EPOCH.elapsed().map_or(0, |now| now.as_secs()));
        self.widgets = widgets;
    }
}

/// A folder and the running rows that stand in it: two sessions of one folder show the same widgets, read once.
struct Folder {
    root: PathBuf,
    rows: Vec<Arc<Workspace>>,
}

/// The folders a look has still to read, and those being read.
#[derive(Default)]
struct Turn {
    waiting: Vec<Folder>,
    out: HashSet<PathBuf>,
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
            folders.retain(|folder| !turn.out.contains(&folder.root));
            turn.waiting = folders;
        }
        let looks = self.clone();
        let _ = tokio::time::timeout(ANSWER, tokio::task::spawn_blocking(move || looks.read_all())).await;
    }

    fn read_all(&self) {
        loop {
            let folder = {
                let mut turn = self.turn();
                let Some(folder) = turn.waiting.pop() else { return };
                turn.out.insert(folder.root.clone());
                folder
            };
            sot_platform::hold_point!("rows.widgets.folder", folder.root.display());
            let before = folder.rows[0].held_widgets().widgets.clone();
            let widgets = folder.rows[0].files_mode().map(|files| read_folder(&files, &before)).unwrap_or_default();
            for row in &folder.rows {
                row.held_widgets().put(widgets.clone());
            }
            self.turn().out.remove(&folder.root);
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
