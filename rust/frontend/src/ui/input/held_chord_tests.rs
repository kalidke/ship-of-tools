//! The actions that go on acting while their key is held are a fixed list (`Action::repeats`); everything else acts once.

use super::keybindings::{Action, ACTIONS};

/// The list is the whole of what repeats: a change to it is a change to this test, so a held key never starts or stops acting
/// by an edit nobody read. (A held page key turns a page for each repeat; a held save, toggle or open acts once.)
#[test]
fn the_actions_that_repeat_are_exactly_these() {
    let mut now: Vec<&str> = ACTIONS.iter().filter(|s| s.action.repeats()).map(|s| s.name).collect();
    now.sort_unstable();
    let mut expected = vec![
        "view.scroll_line_up", "widgets.next", "widgets.prev", "widgets.down", "widgets.up", "view.scroll_line_down", "view.page_up", "view.page_down", "preview.table_left", "preview.table_right",
        "nav.down", "nav.up", "preview.png.zoom_in", "preview.png.zoom_out", "preview.png.pan_left", "preview.png.pan_right",
        "preview.png.pan_up", "preview.png.pan_down", "preview.page_next", "preview.page_prev", "repl.interrupt", "preview.up",
        "preview.down", "preview.half_up", "preview.half_down", "chat.mark_older", "chat.mark_newer", "chat.newline", "help.up",
        "help.down", "help.page_up", "help.page_down", "repl.history_prev", "repl.history_next", "repl.newline", "edit.undo",
        "edit.redo", "edit.cut", "edit.paste", "edit.newline", "edit.backspace", "edit.delete", "edit.left", "edit.right", "edit.up",
        "edit.down", "edit.home", "edit.end", "edit.page_up", "edit.page_down", "edit.start", "edit.finish",
    ];
    expected.sort_unstable();
    assert_eq!(now, expected);
    for once in [Action::EditSave, Action::PreviewScalebarToggle, Action::ChatThreadOpen, Action::Quit, Action::HomeToggle, Action::QueueToggle] {
        assert!(!once.repeats(), "{once:?} acts once");
    }
}
