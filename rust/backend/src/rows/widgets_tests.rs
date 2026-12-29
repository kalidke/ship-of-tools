//! Tests of a folder's widgets: what a file in `.sot-widgets` shows, what is refused, what stands in the middle of a write, and
//! when a window is told.

use super::*;
use crate::rows::workspace::{Observation, Phase, SupervisorIdentity};
use serde_json::json;
use sot_protocol::{WidgetState, MAX_WIDGET_LABEL, MAX_WIDGET_POINTS};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

struct Project {
    dir: tempfile::TempDir,
    files: FilesMode,
}

impl Project {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(FOLDER)).unwrap();
        let files = FilesMode::new(dir.path().to_path_buf()).unwrap();
        Project { dir, files }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(FOLDER).join(format!("{name}.json"))
    }

    fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        std::fs::write(self.path(name), text).unwrap();
    }

    /// The file `name`, last written `ago` before now.
    fn written(&self, name: &str, ago: Duration) {
        std::fs::File::options().write(true).open(self.path(name)).unwrap().set_modified(SystemTime::now() - ago).unwrap();
    }

    /// The folder read where its last look gave `before`, whose files are then read whatever their stamps.
    fn read(&self, before: &[Widget]) -> Vec<Widget> {
        let mut kept = before.iter().map(|widget| (widget.name.clone(), Last { stamp: None, widget: Some(widget.clone()) })).collect();
        read_folder(&self.files, &mut kept)
    }

    fn one(&self) -> Option<Widget> {
        let mut widgets = self.read(&[]);
        assert!(widgets.len() <= 1, "{widgets:?}");
        widgets.pop()
    }
}

fn names(widgets: &[Widget]) -> Vec<&str> {
    widgets.iter().map(|widget| widget.name.as_str()).collect()
}

fn unix(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// The format: each form as its file says it, with the file's name and the time of its last write, whatever the file says of
/// either; a label is optional, and a member no one knows is ignored.
#[test]
fn each_form_is_read_with_its_files_name_and_time() {
    let project = Project::new();
    project.write("epoch", r#"{"form": "progress", "label": "epoch", "value": 3, "of": 10, "at": 5, "name": "other", "hue": "x"}"#);
    project.write("fit", "\u{feff}{\"form\": \"image\", \"label\": \"latest fit\", \"file\": \"./out/fit.PNG\", \"state\": \"done\"}");
    project.write("loss", r#"{"form": "series", "points": [0.91, 0.84], "unit": "", "state": "failed"}"#);
    project.write("stage", r#"{"form": "value", "label": "stage", "text": "fitting", "unit": "nm"}"#);
    project.written("epoch", Duration::from_secs(100));
    let at = |name: &str| unix(std::fs::metadata(project.path(name)).unwrap().modified().unwrap());
    let read = serde_json::to_value(project.read(&[])).unwrap();
    assert_eq!(read, json!([
        {"form": "progress", "name": "epoch", "label": "epoch", "at": at("epoch"), "value": 3.0, "of": 10.0},
        {"form": "image", "name": "fit", "label": "latest fit", "at": at("fit"), "file": "out/fit.PNG", "state": "done"},
        {"form": "series", "name": "loss", "label": "", "at": at("loss"), "points": [0.91, 0.84], "state": "failed"},
        {"form": "value", "name": "stage", "label": "stage", "at": at("stage"), "text": "fitting", "unit": "nm"},
    ]));
    assert!(at("epoch") + 99 <= unix(SystemTime::now()));
}

/// Of more than eight, those written in the last 15 minutes come first and then the first by name, so the same eight show at
/// every look while their jobs run, whichever of them wrote last. A file that is no widget takes no place of theirs, and
/// however many old files the folder has, those that are written are seen.
#[test]
fn the_same_eight_show_while_their_jobs_run() {
    let project = Project::new();
    let value = r#"{"form": "value", "text": "x"}"#;
    for n in 0..600 {
        project.write(&format!("old{n:03}"), value);
        project.written(&format!("old{n:03}"), Duration::from_secs(2 * 3600));
    }
    project.write("none", r#"{"form": "picture"}"#);
    let shown = |project: &Project| names(&project.read(&[])).join(" ");
    assert_eq!(shown(&project), "old000 old001 old002 old003 old004 old005 old006 old007");
    for n in 0..5 {
        project.write(&format!("run{n:02}"), value);
    }
    assert_eq!(shown(&project), "old000 old001 old002 run00 run01 run02 run03 run04");
    for look in 0..12u64 {
        for n in 0..12u64 {
            project.write(&format!("run{n:02}"), value);
            project.written(&format!("run{n:02}"), Duration::from_secs((n * 5 + look * 7) % 12));
        }
        assert_eq!(shown(&project), "run00 run01 run02 run03 run04 run05 run06 run07", "look {look}");
    }
    project.written("run03", Duration::from_secs(16 * 60));
    assert_eq!(shown(&project), "run00 run01 run02 run04 run05 run06 run07 run08", "one that has stopped gives its place");
}

/// The bounds cut and refuse nothing: a long label, and the last points of a long series, one of hours of points too.
#[test]
fn a_widget_past_the_bounds_is_cut() {
    let project = Project::new();
    let losses: Vec<String> = (0..50_000).map(|n| format!("{:.16}", 1.0 / f64::from(n + 1))).collect();
    project.write("loss", format!(r#"{{"form": "series", "points": [{}]}}"#, losses.join(", ")));
    let Some(Widget { form: WidgetForm::Series { points, .. }, .. }) = project.one() else { panic!("a series") };
    assert_eq!((points.len(), points[499]), (MAX_WIDGET_POINTS, losses[49_999].parse().unwrap()));

    let project = Project::new();
    let points: Vec<usize> = (0..MAX_WIDGET_POINTS + 20).collect();
    project.write("long", json!({"form": "series", "label": "é".repeat(90), "points": points}).to_string());
    let long = project.one().unwrap();
    assert_eq!(long.label.chars().count(), MAX_WIDGET_LABEL);
    let WidgetForm::Series { points, .. } = long.form else { panic!("a series") };
    assert_eq!((points.len(), points[0]), (MAX_WIDGET_POINTS, 20.0));
}

/// A number that is not finite is left out however the job's language prints it, outside a string alone; the rest of the widget
/// stays.
#[test]
fn a_number_that_is_not_finite_is_left_out() {
    let project = Project::new();
    project.write("loss", r#"{"form": "series", "label": "a \"NaN\" Inf", "points": [1, NaN, -Infinity, nan, 2, Inf, null, -inf, 3]}"#);
    let loss = project.one().unwrap();
    assert_eq!(loss.label, "a \"NaN\" Inf");
    assert_eq!(loss.form, WidgetForm::Series { points: vec![1.0, 2.0, 3.0], unit: None });
    project.write("loss", r#"{"form": "progress", "value": NaN, "of": 10}"#);
    assert_eq!(project.one(), None, "a progress with one is no widget");
}

/// A file caught in the middle of a write shows what it last said until it reads again; one that reads and is no widget, one
/// that is gone and one past 1 MiB show nothing.
#[test]
fn a_half_written_file_leaves_the_widget_as_it_last_read() {
    let project = Project::new();
    let whole = r#"{"form": "progress", "label": "é", "value": 3, "of": 10}"#;
    project.write("epoch", whole);
    let before = project.read(&[]);
    assert_eq!(before.len(), 1);
    for cut in 0..whole.len() {
        project.write("epoch", &whole.as_bytes()[..cut]);
        assert_eq!(project.read(&before), before, "cut at {cut}");
        assert_eq!(project.one(), None, "and nothing was read before");
    }
    project.write("epoch", whole.replace('3', "4"));
    assert_eq!(project.read(&before)[0].form, WidgetForm::Progress { value: 4.0, of: 10.0 });
    for none in ["[]", "3", r#"{"form": "picture"}"#, r#"{"form": "progress", "value": 3}"#, r#"{"value": 3, "of": 10}"#] {
        project.write("epoch", none);
        assert_eq!(project.read(&before), [], "{none}");
    }
    let padded = |bytes: usize| format!("{whole}{}", " ".repeat(bytes - whole.len()));
    project.write("epoch", padded(1024 * 1024));
    assert_eq!(project.read(&[]).len(), 1);
    project.write("epoch", padded(1024 * 1024 + 1));
    assert_eq!(project.read(&before), []);
    std::fs::remove_file(project.path("epoch")).unwrap();
    assert_eq!(project.read(&before), []);
}

/// A file that stands as it last read is not read again: what it was is what it is. One that has changed is, and so is one that was
/// changed so shortly before it was read that a later write may have the same times.
#[test]
fn a_file_that_has_not_changed_is_not_read_again() {
    let project = Project::new();
    let text = |text: &str| project.write("stage", json!({"form": "value", "text": text}).to_string());
    let said = |kept: &mut Kept| match read_folder(&project.files, kept).pop().unwrap().form { WidgetForm::Value { text, .. } => text, other => panic!("{other:?}") };
    let mut kept = Kept::new();
    text("a");
    assert_eq!(said(&mut kept), "a");
    assert!(kept["stage"].stamp.is_none(), "a file just written is known again by no stamp");
    let stands = Stamp::of(&std::fs::metadata(project.path("stage")).unwrap());
    kept.get_mut("stage").unwrap().stamp = Some(stands);
    let Some(Widget { form: WidgetForm::Value { text: last, .. }, .. }) = &mut kept.get_mut("stage").unwrap().widget else { panic!("a value") };
    *last = "as it was".into();
    assert_eq!(said(&mut kept), "as it was", "read again");
    for other in [Stamp { bytes: stands.bytes + 1, ..stands }, Stamp { written: stands.written + 1, ..stands }, Stamp { changed: stands.changed + 1, ..stands }] {
        kept.get_mut("stage").unwrap().stamp = Some(other);
        assert_eq!(said(&mut kept), "a", "not read again");
    }
    std::fs::remove_file(project.path("stage")).unwrap();
    read_folder(&project.files, &mut kept);
    assert!(kept.is_empty(), "a file that is gone is forgotten");
}

/// A page is another one when a file takes its place, however long ago that file was written.
#[cfg(unix)]
#[test]
fn a_page_replaced_by_an_older_file_is_another() {
    let project = Project::new();
    let (page, draft) = (project.dir.path().join("run.html"), project.dir.path().join("draft.html"));
    std::fs::write(&page, "<p>1</p>").unwrap();
    std::fs::write(&draft, "<p>2</p>").unwrap();
    std::fs::File::options().write(true).open(&draft).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
    std::thread::sleep(Duration::from_millis(30));
    project.write("run", r#"{"form": "page", "page": "run.html"}"#);
    let made = || project.one().unwrap().made.unwrap();
    let before = made();
    assert_eq!(made(), before);
    std::thread::sleep(Duration::from_millis(30));
    std::fs::rename(&draft, &page).unwrap();
    assert!(made() > before, "{} after {before}", made());
}

/// A file's name is the widget's, whole and as it is, so two files are two widgets; a name that is no text, a hidden file and
/// one of another kind are none.
#[test]
fn a_widgets_name_is_its_files_whole() {
    let project = Project::new();
    let value = r#"{"form": "value", "text": "x"}"#;
    let runs = [1, 2].map(|seed| format!("train_lr0.001_bs64_hidden256_dropout0.1_seed{seed}"));
    let longest = "z".repeat(250);
    for file in ["a b", "a-b", "a..b", ".hidden", "..", &runs[0], &runs[1], &longest] {
        project.write(file, value);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        std::fs::write(project.dir.path().join(FOLDER).join(std::ffi::OsStr::from_bytes(b"\xff.json")), value).unwrap();
    }
    std::fs::write(project.dir.path().join(FOLDER).join(".epoch.json.tmp.1"), value).unwrap();
    std::fs::write(project.dir.path().join(FOLDER).join("notes.txt"), value).unwrap();
    assert_eq!(names(&project.read(&[])), ["a b", "a-b", "a..b", &runs[0], &runs[1], &longest]);
}

/// A day without a write and a widget is not shown; its file stays. One that has not read since is as old as what it last said.
#[test]
fn a_widget_not_written_for_a_day_is_not_shown() {
    let project = Project::new();
    project.write("epoch", r#"{"form": "value", "text": "x"}"#);
    project.written("epoch", Duration::from_secs(24 * 3600 - 60));
    let before = project.read(&[]);
    assert_eq!(before.len(), 1);
    project.written("epoch", Duration::from_secs(24 * 3600 + 60));
    assert_eq!(project.read(&before), []);
    assert!(project.path("epoch").exists());
    project.write("epoch", "{");
    let old = Widget { at: unix(SystemTime::now()) - 25 * 3600, ..before[0].clone() };
    assert_eq!(project.read(&[old]), []);
}

/// One that waits for its person writes nothing until they come: it is shown for as long as its file says so, before those that run.
#[test]
fn a_widget_that_waits_for_its_person_stays_and_comes_first() {
    let project = Project::new();
    let asks = r#"{"form": "value", "text": "x", "state": "asks"}"#;
    for (name, days) in [("zz", 3), ("zy", 40)] {
        project.write(name, asks);
        project.written(name, Duration::from_secs(days * 24 * 3600));
    }
    project.write("old", r#"{"form": "value", "text": "x"}"#);
    project.written("old", Duration::from_secs(3 * 24 * 3600));
    for n in 0..9 {
        project.write(&format!("run{n}"), r#"{"form": "value", "text": "x"}"#);
    }
    let first = project.read(&[]);
    assert_eq!(names(&first).join(" "), "run0 run1 run2 run3 run4 run5 zy zz");
    project.write("zz", r#"{"form": "value", "text": "x", "state": "done"}"#);
    project.written("zz", Duration::from_secs(3 * 24 * 3600));
    assert_eq!(names(&project.read(&first)).join(" "), "run0 run1 run2 run3 run4 run5 run6 zy", "one that has its answer goes as any other");
}

/// An image's file is a picture in the project's folder: a path that leaves it by `..`, from the root or through a link, and a
/// file of another kind are no widget; a file that is not there yet is one.
#[test]
fn an_images_file_is_a_picture_in_the_projects_folder() {
    let project = Project::new();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("a.png"), "").unwrap();
    std::fs::create_dir(project.dir.path().join("out")).unwrap();
    std::fs::write(project.dir.path().join("out/a.png"), "").unwrap();
    let absolute = project.files.root_path().join("out/a.png");
    let mut cases = vec![
        ("out/a.png", true), ("out/b.jpeg", true), ("out/c.JPG", true), ("d.svg", true),
        ("../a.png", false), ("out/../../a.png", false), (absolute.to_str().unwrap(), false), ("", false), ("out", false), ("out/a.gif", false),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.path(), project.dir.path().join("results")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("a.png"), project.dir.path().join("link.png")).unwrap();
        std::os::unix::fs::symlink(project.dir.path().join("out"), project.dir.path().join("inside")).unwrap();
        cases.extend([("results/a.png", false), ("link.png", false), ("inside/a.png", true)]);
    }
    for (file, is) in cases {
        project.write("fit", json!({"form": "image", "file": file}).to_string());
        assert_eq!(project.one().is_some(), is, "{file:?}");
    }
}

/// A folder of widgets, or a widget's file, that is a link out of the project shows nothing; a link inside it does; and a file
/// that is no regular one is not waited on.
#[cfg(unix)]
#[test]
fn a_link_out_of_the_project_is_not_read() {
    use std::os::unix::fs::symlink;
    let value = r#"{"form": "value", "text": "x"}"#;
    let project = Project::new();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("far.json"), value).unwrap();
    std::fs::write(project.dir.path().join("near.json"), value).unwrap();
    symlink(outside.path().join("far.json"), project.path("far")).unwrap();
    symlink(project.dir.path().join("near.json"), project.path("near")).unwrap();
    let fifo = std::ffi::CString::new(project.path("fifo").to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    assert_eq!(names(&project.read(&[])), ["near"]);

    std::fs::remove_dir_all(project.dir.path().join(FOLDER)).unwrap();
    assert_eq!(project.read(&[]), [], "no folder");
    symlink(outside.path(), project.dir.path().join(FOLDER)).unwrap();
    assert_eq!(project.read(&[]), []);
}

/// A page is an HTML file of the project's folder by an image's rule, or one of the release's by a bare name. The daemon says when it or
/// its data was last written, to the millisecond and whatever the widget's file says of it, so a page written again is asked for again, and
/// so is the last of two writes of its data in one second.
#[test]
fn a_pages_file_is_in_the_project_and_its_last_write_is_told() {
    let project = Project::new();
    std::fs::write(project.dir.path().join("run.html"), "<p>1</p>").unwrap();
    let page = |page: &str| project.write("run", json!({"form": "page", "page": page, "size": "l", "made": 5, "data": {"a": 1}}).to_string());
    let read = || project.one().map(|widget| (widget.page.unwrap(), widget.made.unwrap()));
    // a minute ahead, so that the change these settings are themselves is not the last
    let now = (unix(SystemTime::now()) + 60) * 1000;
    let written = |path: PathBuf, at: u64| std::fs::File::options().write(true).open(path).unwrap().set_modified(UNIX_EPOCH + Duration::from_millis(at)).unwrap();
    page("./run.html");
    for (html, data, made) in [(1, 0, 1), (456, 0, 456), (456, 700, 700), (456, 900, 900)] {
        written(project.dir.path().join("run.html"), now + html);
        written(project.path("run"), now + data);
        assert_eq!(read(), Some(("run.html".into(), now + made)));
    }
    for (named, reads) in [("later.html", true), ("training", true), ("run.txt", false), ("../run.html", false), ("/etc/run.html", false)] {
        page(named);
        written(project.path("run"), now + 7);
        assert_eq!(read(), reads.then(|| (named.to_string(), now + 7)), "{named}");
        project.write("run", json!({"form": "progress", "value": 1, "of": 2, "page": named}).to_string());
        let bar = project.one().expect("a graphic stands without its page");
        assert_eq!((bar.page.as_deref(), bar.made.is_some()), (reads.then_some(named), reads), "{named} beside a graphic");
    }
}

/// One widget is given whole, with its file's `data` and where its page stands, only while its session shows it.
#[tokio::test]
async fn one_widget_is_given_whole_with_its_data() {
    let project = Project::new();
    std::fs::write(project.dir.path().join("run.html"), "<p>1</p>").unwrap();
    project.write("run", r#"{"form": "page", "page": "run.html", "data": {"loss": [0.9, 0.8]}}"#);
    project.write("odd", r#"{"form": "page", "page": "training", "data": [1]}"#);
    project.write("fit", r#"{"form": "image", "file": "out/fit.png", "page": "run.html", "data": {"a": 1}}"#);
    let rows = Workspaces::new();
    let running = row(&rows, "a", project.dir.path(), Phase::Ready);
    let id = running.workspace_id.clone();
    let ended = row(&rows, "b", project.dir.path(), Phase::EndedNoRespawn);
    let why = |row: &str, name: &str| whole(&rows.list(), row, name, true).err();
    assert_eq!(why(&id, "run"), Some(NoWidget::NotShown), "nothing is given that no look has seen");
    Looks::default().look(&rows.list()).await;
    let run = whole(&rows.list(), &id, "run", true).unwrap();
    assert_eq!((run.data, run.file.as_deref(), run.root.as_path()), (json!({"loss": [0.9, 0.8]}), Some("run.html"), project.dir.path()));
    let fit = |page: bool| { let of = whole(&rows.list(), &id, "fit", page).unwrap(); (of.data, of.file) };
    assert_eq!((fit(false), fit(true)), ((json!({"a": 1}), Some("out/fit.png".into())), (json!({"a": 1}), Some("run.html".into()))), "the picture of its small card, and the page of its full one");
    let odd = whole(&rows.list(), &id, "odd", true).unwrap();
    assert_eq!((odd.data, odd.file), (json!({}), None), "what is no object is none, and a page of the release is no file of the folder");
    for (row, name) in [(ended.workspace_id.as_str(), "run"), (id.as_str(), "none"), ("ws-other", "run")] {
        assert_eq!(why(row, name), Some(NoWidget::NotShown), "{row} {name}");
    }
    project.write("run", r#"{"form": "page", "page": "run.html", "data": {"loss": [0.9"#);
    assert_eq!(why(&id, "run"), Some(NoWidget::InAWrite), "a file caught in a write is there");
}

/// The Widgets page is given the running rows of this computer that have widgets, then the other computers' as its window told them:
/// none a second time under this computer's name, and all cut together as a list is.
#[tokio::test]
async fn the_page_is_given_every_computers_sessions_with_widgets() {
    let (project, empty) = (Project::new(), Project::new());
    project.write("epoch", r#"{"form": "progress", "value": 3, "of": 10}"#);
    let rows = Workspaces::new();
    let own = row(&rows, "a", project.dir.path(), Phase::Ready);
    let bare = row(&rows, "b", empty.dir.path(), Phase::Ready);
    *bare.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: "w".into(), node: "n".into() });
    Looks::default().look(&rows.list()).await;
    let told = |host: &str, points: usize| SessionWidgets {
        host: host.into(), row: "ws-far-1".into(), handle: String::new(), name: "far".into(), state: "waiting".into(),
        widgets: vec![Widget::new("loss", 1, WidgetForm::Series { points: vec![0.123_456_789_012_345_6; points], unit: None })],
        project: None, group: None,
    };
    let agents = json!({own.agent_name(): {"host": "host-a", "state": "blocked"}});
    let given = sessions(&rows.list(), Some(&agents), "host-a", vec![told("host-b", 3), told("host-a", 3), SessionWidgets { widgets: Vec::new(), ..told("host-c", 0) }], "");
    let named: Vec<_> = given.iter().map(|s| (s.host.as_str(), s.row.as_str(), s.name.as_str(), s.state.as_str())).collect();
    assert_eq!(named, [("host-a", own.workspace_id.as_str(), "a", "blocked"), ("host-b", "ws-far-1", "far", "waiting")]);
    let shown = sessions(&rows.list(), None, "host-a", Vec::new(), &format!("host-a/{}", bare.workspace_id));
    assert_eq!(shown.iter().map(|s| (s.name.as_str(), s.project.is_some(), s.widgets.len())).collect::<Vec<_>>(), [("a", false, 1), ("b", true, 0)], "the shown one also without any, with its project");
    let many = sessions(&[], None, "host-a", (0..200).map(|_| told("host-b", MAX_WIDGET_POINTS)).collect(), "");
    let bytes: usize = many.iter().map(|session| serde_json::to_vec(&session.widgets).unwrap().len()).sum();
    assert!(many.len() == 200 && bytes <= sot_protocol::MAX_WIDGETS_BYTES, "{bytes}");
}

fn row(rows: &Workspaces, name: &str, root: &Path, phase: Phase) -> Arc<Workspace> {
    let row = rows.insert(Workspace::from_label(name, root.to_path_buf(), false, "claude".into(), name.into(), String::new()));
    let supervisor = SupervisorIdentity { pid: 7, created: 7 };
    assert!(row.apply_phase_observation(Observation::Phase { phase, supervisor, run: Some(uuid::Uuid::from_u128(1)) }));
    row
}

/// A widget is its folder's: each running session of the folder shows it, on its `states` entry too, one that does not run
/// shows none, and a daemon that starts again reads it from its file.
#[tokio::test]
async fn the_sessions_of_a_folder_show_its_widgets_while_they_run() {
    let project = Project::new();
    project.write("epoch", r#"{"form": "progress", "value": 3, "of": 10, "state": "done"}"#);
    for _start in 0..2 {
        let rows = Workspaces::new();
        let (a, b) = (row(&rows, "a", project.dir.path(), Phase::Ready), row(&rows, "b", project.dir.path(), Phase::Ready));
        let ended = row(&rows, "c", project.dir.path(), Phase::EndedNoRespawn);
        Looks::default().look(&rows.list()).await;
        assert_eq!(names(&a.widgets()), ["epoch"]);
        assert_eq!(a.widgets()[0].state, Some(WidgetState::Done));
        assert_eq!(a.widgets(), b.widgets());
        assert_eq!(ended.widgets(), []);
        let agents: serde_json::Map<String, Value> = [("a".to_string(), json!({"host": "host-a"}))].into_iter().collect();
        let entry = serde_json::to_value(&crate::rows::work_state::states(&rows.list(), &agents, "host-a", &[])[0]).unwrap();
        assert_eq!((&entry["widget"]["name"], &entry["widgets"][0]["value"]), (&json!("epoch"), &json!(3.0)));
    }
}

/// The answer that says every session's state is cut as the list is: many sessions with long series make no long one, and the
/// one widget beside each list is of the list.
#[test]
fn the_states_answer_is_cut_as_the_list_is() {
    let series = |name: &str| Widget::new(name, 1, WidgetForm::Series { points: vec![0.123_456_789_012_345_6; MAX_WIDGET_POINTS], unit: None });
    let session = |n: usize| -> sot_protocol::DeclaredSession {
        let session = json!({"handle": format!("s{n}"), "state": "working", "summary": "", "status_at": "", "widgets": [series("a"), series("b")]});
        serde_json::from_value(session).unwrap()
    };
    let declared: Vec<_> = (0..60).map(|n| ("far".to_string(), session(n))).collect();
    let rows = crate::rows::work_state::states(&[], &serde_json::Map::new(), "host-a", &declared);
    let bytes = serde_json::to_vec(&rows).unwrap().len();
    assert!(bytes < 2 * sot_protocol::MAX_WIDGETS_BYTES, "{bytes}");
    assert!(rows.len() == 60 && rows.iter().all(|row| row.widgets.len() == 2 && row.widget.as_ref() == row.widgets.first()));
}

/// The ready-made page `training` says how far it is in its data, so its line does; numbers of the widget's own come first, and no other page's
/// data is read for it.
#[tokio::test]
async fn a_learning_networks_line_says_the_epochs_of_its_data() {
    let project = Project::new();
    let data = json!({"epoch": 47.5, "epochs": 120, "loss": [1.0]});
    project.write("a", json!({"form": "page", "page": "training", "data": data}).to_string());
    project.write("b", json!({"form": "page", "page": "training", "value": 2, "of": 9, "data": data}).to_string());
    project.write("c", json!({"form": "page", "page": "computers", "data": data}).to_string());
    project.write("d", json!({"form": "page", "page": "training", "now": "network 2", "read": 5, "every": 60}).to_string());
    let rows = Workspaces::new();
    let session = row(&rows, "a", project.dir.path(), Phase::Ready);
    Looks::default().look(&rows.list()).await;
    assert_eq!(session.widgets().iter().map(|w| w.far()).collect::<Vec<_>>(), [Some((47.5, Some(120.0))), Some((2.0, Some(9.0))), None, None]);
    let said = &session.widgets()[3];
    assert_eq!((said.now.as_str(), said.read, said.every), ("network 2", Some(5), Some(60)));
    let whole = whole(&rows.list(), &session.workspace_id, "a", true).expect("the widget");
    assert_eq!((whole.widget.far(), whole.data), (Some((47.5, Some(120.0))), data), "asked for whole it says the same, with its data");
}

/// A folder that does not answer holds a thread and its own widgets, which stay as they were; the next look reads the others.
#[cfg(debug_assertions)]
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_does_not_answer_holds_up_its_own_widgets_alone() {
    let (stuck, well) = (Project::new(), Project::new());
    let value = |text: &str| json!({"form": "value", "text": text}).to_string();
    let rows = Workspaces::new();
    let (held, free) = (row(&rows, "stuck", stuck.dir.path(), Phase::Ready), row(&rows, "well", well.dir.path(), Phase::Ready));
    let said = |row: &Workspace| match &row.widgets()[0].form { WidgetForm::Value { text, .. } => text.clone(), other => panic!("{other:?}") };
    for project in [&stuck, &well] { project.write("w", value("1")) }
    let looks = Looks::default();
    looks.look(&rows.list()).await;
    assert_eq!((said(&held), said(&free)), ("1".into(), "1".into()));

    let arm = sot_platform::test_hold::Holds::here().arm("rows.widgets.folder").key(stuck.dir.path().display()).hold(1);
    for project in [&stuck, &well] { project.write("w", value("2")) }
    looks.look(&rows.list()).await;
    arm.reached(0);
    let started = std::time::Instant::now();
    looks.look(&rows.list()).await;
    assert!(started.elapsed() < ANSWER, "the folder that is out is not waited for again: {:?}", started.elapsed());
    assert_eq!((said(&held), said(&free)), ("1".into(), "2".into()));
    let one = |row: &Workspace| whole(&rows.list(), &row.workspace_id, "w", false).map(|of| of.widget.name);
    // out is a folder whose own read is that old, and that read began a little after the look that waited for it
    let out = held.held_widgets().asked.expect("the read is held").elapsed();
    tokio::time::sleep(ANSWER.saturating_sub(out) + Duration::from_millis(1)).await;
    assert_eq!((one(&held), one(&free)), (Err(NoWidget::FolderOut), Ok("w".into())), "nor is it asked for one of its widgets");
    arm.release(0);
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while said(&held) != "2" {
        assert!(std::time::Instant::now() < until, "the folder that answered was not read");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// While no window is connected no folder is read; with one, a change is told within a look, and a job that writes all the time
/// is told once in 3 s.
#[tokio::test(start_paused = true)]
async fn a_change_is_told_within_a_look_and_at_most_once_in_three_seconds() {
    let project = Project::new();
    let rows = Workspaces::new();
    let session = row(&rows, "a", project.dir.path(), Phase::Ready);
    let write = |n: u32| project.write("epoch", json!({"form": "progress", "value": n, "of": 100}).to_string());
    write(0);
    let (tx, mut told) = broadcast::channel(64);
    let window = Arc::new(AtomicBool::new(false));
    let connected = window.clone();
    let looks = tokio::spawn(run(rows.clone(), tx, move || connected.load(Ordering::Relaxed)));
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert!(told.try_recv().is_err() && session.widgets().is_empty(), "read for no one");

    window.store(true, Ordering::Relaxed);
    let since = tokio::time::Instant::now();
    assert_eq!(told.recv().await.unwrap().action, "agent_state");
    assert!(since.elapsed() <= EVERY, "{:?}", since.elapsed());
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert!(told.try_recv().is_err(), "told once, and nothing changed since");

    let since = tokio::time::Instant::now();
    let mut times = Vec::new();
    for n in 1..=60 {
        write(n);
        tokio::time::sleep(Duration::from_millis(500)).await;
        while told.try_recv().is_ok() { times.push(since.elapsed()) }
    }
    assert!((9..=11).contains(&times.len()), "{times:?}");
    assert!(times.windows(2).all(|two| two[1] - two[0] >= AFTER_A_CHANGE - Duration::from_millis(500)), "{times:?}");
    looks.abort();
}
