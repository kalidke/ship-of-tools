//! `git`'s part of the suggestion: one asking for each row in the life of the daemon, a bound that ends a held `git`, and
//! the three facts read from a real checkout.

use sot_platform::test_hold::Holds;
use sot_platform::test_wait::run_within;

use super::*;
use crate::shared_service::tests::patient;

const BOUND: Duration = Duration::from_secs(30);

fn row(workspaces: &Workspaces, label: &str, folder: &Path) -> Arc<Workspace> {
    workspaces.insert(Workspace::from_label(label, folder.to_path_buf(), false, "none".into(), String::new(), String::new()))
}

fn git(dir: &Path, args: &[&str]) {
    run_within(std::process::Command::new("git").current_dir(dir).args(args), BOUND).ok();
}

/// A checkout in a folder of its own, with `origin` set to `url` when one is given.
fn checkout(url: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::Builder::new().prefix("sot-suggest-").tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    if let Some(url) = url {
        git(dir.path(), &["remote", "add", "origin", url]);
    }
    dir
}

/// The folder, the path from the checkout's top and each remote of a real checkout are read as the session's own command
/// reads them, at the top and in a folder below it, with no remote, with two, and with links resolved; a folder in no
/// checkout gives nothing.
#[tokio::test]
async fn a_row_in_a_checkout_has_its_folder_its_path_and_its_remotes_read_from_git() {
    let top = checkout(Some("https://forge.example/acme/widget.git"));
    git(top.path(), &["remote", "add", "mirror", "git@forge.example:acme/mirror.git"]);
    let below = top.path().join("src/deep");
    std::fs::create_dir_all(&below).unwrap();
    let bare = checkout(None);
    let outside = tempfile::tempdir().unwrap();

    let workspaces = Workspaces::new();
    let rows = [("top", top.path()), ("below", below.as_path()), ("none", bare.path()), ("outside", outside.path())];
    let ids: Vec<String> = rows.iter().map(|(label, folder)| row(&workspaces, label, folder).workspace_id.clone()).collect();
    let found: HashMap<String, Found> = patient().found(&workspaces).await.into_iter().collect();

    let folder = |p: &Path| std::fs::canonicalize(p).unwrap().to_str().unwrap().to_string();
    let remotes = vec!["https://forge.example/acme/widget.git".to_string(), "git@forge.example:acme/mirror.git".to_string()];
    assert_eq!(found[&ids[0]], Found { folder: folder(top.path()), path: String::new(), remotes: remotes.clone() });
    assert_eq!(found[&ids[1]], Found { folder: folder(&below), path: "src/deep".into(), remotes });
    assert_eq!(found[&ids[2]], Found { folder: folder(bare.path()), path: String::new(), remotes: vec![] }, "a checkout with no remote");
    assert!(!found.contains_key(&ids[3]), "a folder in no checkout gives nothing: {found:?}");
}

/// A row with a project, the inert default anchor and a folder that is gone are never asked of `git`.
#[tokio::test]
async fn a_row_with_a_project_the_anchor_and_a_missing_folder_are_not_asked() {
    let dir = checkout(Some("https://forge.example/acme/widget.git"));
    let workspaces = Workspaces::new();
    let placed = row(&workspaces, "placed", dir.path());
    *placed.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: "ws-1".into(), node: "Atlas".into() });
    let anchor = row(&workspaces, "anchor", dir.path());
    workspaces.set_default(&anchor.workspace_id);
    row(&workspaces, "gone", &dir.path().join("not-there"));
    assert!(Suggest::candidates(&workspaces).iter().all(|w| w.slug == "gone"), "only the row with no project and no anchor is a candidate");
    assert!(patient().found(&workspaces).await.is_empty());
}

/// `git` is asked once for each row however many readers ask at once, and a `git` that does not finish by its bound is ended
/// with its tree and gives the row no suggestion, which a later read does not ask again. The first reader is held before
/// `git` starts (the hold point), so the second is known to have arrived while it waits. The runtime's clock stands still, so
/// only the bound given to `git` can end it.
#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn git_is_asked_once_for_a_row_and_one_that_passes_its_bound_gives_nothing_and_is_not_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let (log, git_path) = (dir.path().join("log"), dir.path().join("fake-git"));
    // A program that records each start and then holds, as a git on a stuck network folder does.
    sot_platform::test_exec::write_executable(&git_path, format!("#!/bin/sh\necho \"$$ $@\" >> {}\nexec sleep 60\n", log.display()));
    let folder = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    let id = row(&workspaces, "held", folder.path()).workspace_id.clone();
    let suggest = Arc::new(Suggest::with(git_path, Duration::from_millis(300)));

    let arm = Holds::here().arm("shared.suggest.folder").key(&id).hold(1);
    let ask = || {
        let (suggest, workspaces) = (suggest.clone(), workspaces.clone());
        tokio::spawn(async move { suggest.found(&workspaces).await })
    };
    let (first, second) = (ask(), ask());
    arm.reached_async(0).await;
    assert!(!log.exists(), "git has not started while the first reader is held before it");
    arm.release(0);
    assert!(first.await.unwrap().is_empty() && second.await.unwrap().is_empty(), "no suggestion from a git past its bound");
    let runs = || std::fs::read_to_string(&log).unwrap().lines().count();
    assert_eq!(runs(), 1, "two readers asked git once: {:?}", std::fs::read_to_string(&log));
    assert!(suggest.found(&workspaces).await.is_empty());
    assert_eq!(runs(), 1, "a row that gave nothing is not asked again");
    // The program was ended at the bound: its process, whose id it recorded, is gone.
    #[cfg(target_os = "linux")]
    {
        let pid = std::fs::read_to_string(&log).unwrap().split_whitespace().next().unwrap().to_string();
        assert!(!Path::new("/proc").join(&pid).exists(), "the held git (process {pid}) still runs");
    }
}

/// A folder that does not answer, one on a network mount that is stuck for example, costs its own row its suggestion once the
/// bound has passed, and no other row its own: the read answers with the rest, and a later read does not wait for that folder
/// again. The stuck folder is held at the hold point, before anything is asked of it, and the bound passes by the runtime's
/// clock, which the test moves.
#[tokio::test(start_paused = true)]
async fn a_folder_that_does_not_answer_costs_its_own_row_its_suggestion_and_no_other_row_its_own() {
    let (stuck, well) = (tempfile::tempdir().unwrap(), checkout(None));
    let workspaces = Workspaces::new();
    let stuck = row(&workspaces, "stuck", stuck.path()).workspace_id.clone();
    let well = row(&workspaces, "well", well.path());
    let suggest = Arc::new(Suggest::with(PathBuf::from("git"), BOUND));

    let arm = Holds::here().arm("shared.suggest.folder").key(&stuck).hold(1);
    let read = tokio::spawn({
        let (suggest, workspaces) = (suggest.clone(), workspaces.clone());
        async move { suggest.found(&workspaces).await }
    });
    arm.reached_async(0).await;
    assert_eq!(suggest.asked(vec![well.clone()]).await.len(), 1, "the other row's folder has answered");
    let known = || { let (found, asks) = suggest.known(&workspaces); (found.into_iter().map(|(id, _)| id).collect::<Vec<_>>(), asks) };
    assert_eq!(known(), (vec![well.workspace_id.clone()], true), "what is known now is given with no wait");
    tokio::time::advance(BOUND).await;
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert!(read.is_finished(), "the read still waits for the folder that does not answer");
    let ids = |found: Vec<(String, Found)>| found.into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    assert_eq!(ids(read.await.unwrap()), [well.workspace_id.clone()]);
    assert_eq!(ids(suggest.found(&workspaces).await), [well.workspace_id.clone()], "a later read");
    assert_eq!(known(), (vec![well.workspace_id.clone()], false), "and nothing is left to ask");
    assert_eq!(arm.arrivals(), 1, "the folder that did not answer was asked again");
    arm.release(0);
}

/// A `git` that cannot start, or exits with an error, gives no suggestion.
#[cfg(unix)]
#[tokio::test]
async fn a_git_that_is_missing_or_fails_gives_the_row_no_suggestion() {
    let dir = tempfile::tempdir().unwrap();
    let failing = dir.path().join("failing-git");
    sot_platform::test_exec::write_executable(&failing, "#!/bin/sh\nexit 128\n");
    let folder = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    row(&workspaces, "r", folder.path());
    for program in [dir.path().join("no-such-git"), failing] {
        assert!(Suggest::with(program.clone(), BOUND).found(&workspaces).await.is_empty(), "{}", program.display());
    }
}
