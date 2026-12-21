use super::*;
use sot_platform::test_hold::Holds;

/// A folder that does not answer is waited for as long as the bound and no longer, and the words say so; the next listing of
/// it, once it answers, is whole.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_that_does_not_answer_is_given_up_at_the_bound() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("notes.txt"), "x").unwrap();
    let rows = Workspaces::new();
    let ws = rows.insert(Workspace::from_label("held-listing", dir.path().to_path_buf(), false, "none".into(), String::new(), String::new()));
    let arm = Holds::here().arm("files.listing").key(&ws.workspace_id).hold(1);
    let said = listed(ws.clone(), "files:".to_string(), Duration::from_millis(50)).await.map_err(|e| format!("{e:#}"));
    assert_eq!(said.err().as_deref(), Some("the folder did not answer within 0 s"));
    arm.reached_async(0).await;
    arm.release(0);
    let rows = listed(ws, "files:".to_string(), LISTING_BOUND).await.unwrap();
    assert_eq!(rows.into_iter().map(|row| row.id).collect::<Vec<_>>(), ["files:notes.txt"]);
}
