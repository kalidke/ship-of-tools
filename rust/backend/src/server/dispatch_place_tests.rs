use super::*;

#[test]
fn the_lists_are_disjoint_and_reasoned() {
    for (name, reason) in INLINE.iter().chain(POOLED).chain(ORDERED) {
        assert!(!reason.is_empty(), "{name} has no reason");
    }
    for (name, _) in INLINE {
        assert!(POOLED.iter().chain(ORDERED).all(|(o, _)| o != name), "{name} is in two lists");
    }
    for (name, _) in ORDERED {
        assert!(POOLED.iter().all(|(o, _)| o != name), "{name} is in two lists");
    }
    assert_eq!(place(op::PING), Place::Inline);
    assert_eq!(place(op::WORKSPACE_LIST), Place::Inline);
    assert_eq!(place(op::QUARTO_OPEN), Place::Job);
    assert_eq!(place(op::PREVIEW_GET), Place::Pooled);
    assert_eq!(place("no.such"), Place::Job);
    // A chat request waits on Slack (the setup ops also on a file's write and a reload): each is a job, never in the loop.
    for name in [op::CHAT_POST, op::CHAT_POST_FILE, op::CHAT_DELETE_POST, op::CHAT_READ, op::CHAT_SEEN, op::CHAT_HISTORY, op::CHAT_RESOLVE, op::CHAT_CONNECT, op::CHAT_CHANNELS, op::CHAT_PAIR, op::CHAT_ROW_PAIR, op::CHAT_WORKSPACES, op::SHARED_JOIN, op::SHARED_STATUS, op::SHARED_NODE, op::SHARED_INVITE, op::SHARED_ROW_READ, op::SHARED_ROW_CHANGE, op::SHARED_PROJECTS, op::SHARED_OPEN_PLACE] {
        assert_eq!(place(name), Place::Job, "{name}");
    }
    // The trash is waited for.
    assert_eq!(place(op::WORKSPACE_DELETE_CHAT), Place::Job, "workspace.delete_chat");
    // The release's page is looked for on the disk.
    assert_eq!(place(op::PROJECTS_PAGE), Place::Job, "projects.page");
    // A watch runs in the loop: its reply is written before the loop reads another chat event, and its snapshot is the
    // owner's, so it waits on admission and memory alone.
    for name in [op::CHAT_WATCH, op::CHAT_UNWATCH] {
        assert_eq!(place(name), Place::Inline, "{name}");
    }
    // A widget set waits on memory alone and a series adds to the one before it: in the loop, in the order sent.
    assert_eq!(place(op::SESSION_WIDGET), Place::Inline, "session.widget");
    // Selections apply in the order sent, a later one replacing an earlier one, and off the loop: a share can wait on its
    // row's kernel.
    assert_eq!(place(op::SELECTION_SET), Place::Ordered, "selection.set");
    // A tree read waits on a folder that may be on a network drive, so it is off the loop too, in its row's order.
    for name in [op::TREE_ROOT, op::TREE_CHILDREN] {
        assert_eq!(place(name), Place::Ordered, "{name}");
    }
}
