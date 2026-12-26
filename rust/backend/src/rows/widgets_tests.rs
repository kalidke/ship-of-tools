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

    fn read(&self, before: &[Widget]) -> Vec<Widget> {
        read_folder(&self.files, before)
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

/// The bounds cut and refuse nothing: the newest eight of a folder's widgets, a file that is none taking no place of theirs, a
/// long label, and the last points of a long series.
#[test]
fn a_folder_past_the_bounds_is_cut() {
    let project = Project::new();
    for n in 0..12u64 {
        project.write(&format!("w{n:02}"), r#"{"form": "value", "text": "x"}"#);
        project.written(&format!("w{n:02}"), Duration::from_secs(100 - n));
    }
    project.write("none", r#"{"form": "picture"}"#);
    assert_eq!(names(&project.read(&[])), ["w04", "w05", "w06", "w07", "w08", "w09", "w10", "w11"]);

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
/// that is gone and one past 64 KiB show nothing.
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
    project.write("epoch", padded(64 * 1024));
    assert_eq!(project.read(&[]).len(), 1);
    project.write("epoch", padded(64 * 1024 + 1));
    assert_eq!(project.read(&before), []);
    std::fs::remove_file(project.path("epoch")).unwrap();
    assert_eq!(project.read(&before), []);
}

/// A file's name is the widget's, with a `-` for each character a name does not have, cut to 40; a hidden file and one of
/// another kind are none.
#[test]
fn a_file_name_that_is_no_widget_name_is_made_one() {
    let project = Project::new();
    let value = r#"{"form": "value", "text": "x"}"#;
    for file in ["latest fit", "a..b", ".hidden", "..", &"n".repeat(60)] {
        project.write(file, value);
    }
    std::fs::write(project.dir.path().join(FOLDER).join(".epoch.json.tmp.1"), value).unwrap();
    std::fs::write(project.dir.path().join(FOLDER).join("notes.txt"), value).unwrap();
    assert_eq!(names(&project.read(&[])), ["a..b", "latest-fit", &"n".repeat(40)]);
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
