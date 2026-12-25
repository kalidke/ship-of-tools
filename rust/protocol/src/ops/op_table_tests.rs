// Wire tests for the op table: each wire name it declares is declared once.

use std::collections::HashSet;

use super::*;

#[test]
fn the_op_table_declares_each_wire_name_once() {
    let mut seen = HashSet::new();
    for name in op::ALL {
        assert!(
            seen.insert(*name),
            "the wire name {name:?} is declared by two entries of op_table!"
        );
    }
}

#[test]
fn the_projects_read_is_a_shared_op_of_the_table() {
    assert_eq!(op::SHARED_PROJECTS, "shared.projects");
    assert!(op::ALL.contains(&op::SHARED_PROJECTS));
}

#[test]
fn the_change_of_the_shared_workspace_is_an_event_of_the_table() {
    assert_eq!(op::SHARED_CHANGED, "shared.changed");
    assert!(op::ALL.contains(&op::SHARED_CHANGED));
}

#[test]
fn the_open_place_op_is_a_shared_op_of_the_table() {
    assert_eq!(op::SHARED_OPEN_PLACE, "shared.open_place");
    assert!(op::ALL.contains(&op::SHARED_OPEN_PLACE));
}

#[test]
fn the_place_of_a_session_in_a_project_is_an_op_of_the_table() {
    assert_eq!(op::WORKSPACE_PLACE, "workspace.place");
    assert!(op::ALL.contains(&op::WORKSPACE_PLACE));
}

#[test]
fn the_delete_of_a_chat_is_an_op_of_the_table() {
    assert_eq!(op::WORKSPACE_DELETE_CHAT, "workspace.delete_chat");
    assert!(op::ALL.contains(&op::WORKSPACE_DELETE_CHAT));
}
