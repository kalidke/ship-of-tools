// One action catalog supplies dispatch, resolved shortcut labels and contextual help.
use std::collections::HashMap;
use std::fs;
use crate::ui::persist::discover::find_config_file;
use crate::ui::persist::settings::strip_quotes;
use winit::keyboard::{Key, NamedKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Global,
    /// Files-mode navigation OR the new-session folder picker: the one
    /// action that means the same thing in both (hidden entries).
    FilesOrPicker,
    Workspace,
    Restore,
    Scroll,
    Text,
    /// Selected text can be copied: the focused text preview, or a PDF page with words selected.
    CopyText,
    Picker,
    Nav,
    /// Every pane, a program's too, but not while a picker, prompt or editor has the keys.
    Quit,
    FileNav,
    Files,
    /// The navigation pane in Projects mode, a session held for placing or not.
    Projects,
    Navigation,
    Session,
    File,
    Quarto,
    Julia,
    Repl,
    Pty,
    Llm,
    Pages,
    Image,
    /// Drawing is on over a shown base, or the canvas is shown, in the focused preview.
    Drawing,
    /// The focused preview, whatever it shows (not while editing).
    Preview,
    Reading,
    /// The Chat drawer.
    Chat,
    /// The Widgets drawer.
    Widgets,
    PreviewFile,
    PageScroll,
    Edit,
    Modal,
    Prompt,
    HalfScroll,
    Help,
    DeleteConfirm,
    /// The question that starts a project's chat stands.
    ChatStart,
    /// The question that shows a place's whole address stands.
    PlaceOpen,
    DiscardConfirm,
    StaleEdit,
    /// The Projects page's own, wherever its Queue has not the keys. The keys of this scope and of the next two are the page's: the window
    /// runs none of them (`page_keys.rs`).
    Overview,
    /// The page's Queue.
    Queue,
    /// The decision page the Queue shows.
    QueuePage,
}

pub struct ActionSpec {
    pub action: Action,
    pub name: &'static str,
    pub defaults: &'static [&'static str],
    pub label: &'static str,
    pub detail: &'static str,
    pub group: &'static str,
    pub scope: Scope,
}
macro_rules! actions {
    ($( $action:ident, $name:literal, [$($key:literal),*], $label:literal, $detail:literal, $group:literal, $scope:ident; )*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Action { $($action),* }
        pub static ACTIONS: &[ActionSpec] = &[$(ActionSpec {
            action: Action::$action, name: $name, defaults: &[$($key),*],
            label: $label, detail: $detail, group: $group, scope: Scope::$scope,
        }),*];
        impl Action {
            pub fn spec(self) -> &'static ActionSpec { &ACTIONS[self as usize] }
            fn parse(name: &str) -> Option<Self> {
                match name.trim() {
                    "maximize_pane" => Some(Self::MaximizePane),
                    "restore_layout" => Some(Self::RestoreLayout),
                    $($name => Some(Self::$action),)*
                    _ => None,
                }
            }
        }
    }
}
actions! {
    ToggleHelp, "help.toggle", ["Primary+?"], "Pane actions", "Show actions here for five seconds; press again to browse them in the Help drawer.", "Help", Global;
    ToggleHelpDrawer, "drawer.help", ["F1"], "Help drawer", "Browse and search actions for the pane you were using. Escape restores the previous drawer.", "Help", Global;
    Reconnect, "transport.reconnect", ["F5"], "Reconnect", "Retry backend connections immediately.", "Window", Global;
    ToggleFullscreen, "view.fullscreen", ["F11"], "Fullscreen", "Toggle borderless fullscreen.", "Window", Global;
    FontScaleUp, "font.scale_up", ["Primary+=", "Primary++"], "Larger text", "Increase the frontend font size.", "Window", Global;
    FontScaleDown, "font.scale_down", ["Primary+-", "Primary+_"], "Smaller text", "Decrease the frontend font size.", "Window", Global;
    FontScaleReset, "font.scale_reset", ["Primary+0"], "Reset text size", "Restore the default frontend font size.", "Window", Global;
    FocusPaneLeft, "focus.pane_left", ["Primary+ArrowLeft"], "Focus left", "Move keyboard focus to the pane on the left.", "Window", Global;
    FocusPaneRight, "focus.pane_right", ["Primary+ArrowRight"], "Focus right", "Move keyboard focus to the pane on the right.", "Window", Global;
    FocusPaneUp, "focus.pane_up", ["Primary+ArrowUp"], "Focus above", "Move keyboard focus to the pane above.", "Window", Global;
    FocusPaneDown, "focus.pane_down", ["Primary+ArrowDown"], "Focus below", "Move keyboard focus to the drawer or pane below.", "Window", Global;
    WorkspaceCycleNext, "workspace.cycle_next", ["Shift+ArrowRight"], "Next session", "Switch to the next workspace. In Projects mode, with the navigation cursor on a project or on a row inside one that is not a session's, move it to the next project in the tree's order instead.", "Window", Workspace;
    WorkspaceCyclePrev, "workspace.cycle_prev", ["Shift+ArrowLeft"], "Previous session", "Switch to the previous workspace. In Projects mode, with the navigation cursor on a project or on a row inside one that is not a session's, move it to the previous project in the tree's order instead.", "Window", Workspace;
    WorkspaceFirst, "workspace.first", ["Ctrl+Alt+ArrowLeft"], "First session", "Switch to the first session of the shown session's computer in the session strip, in the order the strip shows.", "Window", Workspace;
    WorkspaceLast, "workspace.last", ["Ctrl+Alt+ArrowRight"], "Last session", "Switch to the last session of the shown session's computer in the session strip, in the order the strip shows.", "Window", Workspace;
    ChatNextPosts, "chat.next_posts", ["Primary+Shift+n"], "Next session with new posts", "Switch to the next session in the session strip whose Slack channel has new posts, wrapping round to the shown session last, and show its Chat drawer.", "Window", Workspace;
    MaximizePane, "pane.maximize", ["Alt+="], "Maximize pane", "Fill the window with the focused pane.", "Window", Global;
    RestoreLayout, "pane.restore", ["Escape"], "Restore layout", "Undo maximization, then wide preview, one layer at a time.", "Window", Restore;
    ToggleWidePreview, "layout.wide_preview", ["Alt++"], "Wide preview", "Hide or show the agent column to give the preview more room.", "Window", Global;
    Selfie, "view.selfie", ["Primary+Shift+s"], "Screenshot", "Save a PNG of the whole frontend window.", "Window", Global;
    StripCycleOrder, "strip.cycle_order", ["Primary+Shift+o"], "Session order", "Cycle the session strip's order: by state, alphabetical, by recent activity.", "Window", Global;
    HomeToggle, "home.toggle", ["Ctrl+h"], "Home page", "Show the home page in the window; Enter on a session in it shows that session here. Where the window cannot show a page it opens in the browser, and the status line says why.", "Window", Global;
    ToggleReplDrawer, "drawer.repl", ["Primary+j"], "Julia drawer", "Show the Julia REPL, again for full height, again to hide it. Changing drawer views keeps Julia running.", "Drawers", Global;
    ToggleTerminalDrawer, "drawer.terminal", ["Primary+t"], "Terminal drawer", "Show the frontend-local terminal, again for full height, again to hide it.", "Drawers", Global;
    ToggleMonitorDrawer, "drawer.monitor", ["Primary+m"], "Monitor drawer", "Show host resource charts, again for full height, again to hide them.", "Drawers", Global;
    ToggleChatDrawer, "drawer.chat", ["Primary+k"], "Chat drawer", "Show the project chat, again for full height, again to hide it.", "Drawers", Global;
    ToggleWidgetsDrawer, "drawer.widgets", ["Primary+w"], "Widgets drawer", "Show how the shown session's jobs are going, from the widgets of its folder, again for every session's over the whole window, again to close them.", "Drawers", Global;
    WidgetsNext, "widgets.next", ["ArrowRight"], "Next widget", "Mark the next widget in the Widgets drawer.", "Widgets", Widgets;
    WidgetsDown, "widgets.down", ["ArrowDown"], "Widget below", "Mark the widget below in the Widgets drawer.", "Widgets", Widgets;
    WidgetsUp, "widgets.up", ["ArrowUp"], "Widget above", "Mark the widget above in the Widgets drawer.", "Widgets", Widgets;
    WidgetsPrev, "widgets.prev", ["ArrowLeft"], "Previous widget", "Mark the previous widget in the Widgets drawer.", "Widgets", Widgets;
    WidgetsOpen, "widgets.open", ["Enter"], "Go to the session", "Show the session of the marked widget, and of a picture its file in the preview.", "Widgets", Widgets;
    WidgetsLarge, "widgets.large", ["Space"], "One widget, large", "Show the marked widget alone, as large as the drawer or the window, and back.", "Widgets", Widgets;
    ScrollLineUp, "view.scroll_line_up", ["Alt+ArrowUp"], "Scroll up one line", "Scroll without moving the input cursor.", "Scroll", Scroll;
    ScrollLineDown, "view.scroll_line_down", ["Alt+ArrowDown"], "Scroll down one line", "Scroll without moving the input cursor.", "Scroll", Scroll;
    TableLeft, "preview.table_left", ["h", "ArrowLeft"], "Scroll left", "Move horizontally through a wide text table.", "Text", Text;
    TableRight, "preview.table_right", ["l", "ArrowRight"], "Scroll right", "Move horizontally through a wide text table.", "Text", Text;
    TableReset, "preview.table_reset", ["0"], "Table start", "Return to the left edge of a wide table.", "Text", Text;
    SessionCreateCodex, "session.create_codex", ["Primary+Enter"], "Create with Codex", "Create a workspace in the selected folder with a Codex agent.", "Picker", Picker;
    SessionCreateBare, "session.create_bare", ["Shift+Enter"], "Create without agent", "Create a workspace in the selected folder with a shell and no agent.", "Picker", Picker;
    SessionCreate, "session.create", ["Enter"], "Create with Claude", "Create a workspace in the selected folder with a Claude Code agent.", "Picker", Picker;
    SessionAccountNext, "session.account_next", ["Tab"], "Next account", "Cycle which login account the new session will use. Hidden when only one account is discovered.", "Picker", Picker;
    CopyPath, "files.copy_path", ["Primary+c"], "Copy path", "Copy the selected file's backend path to the clipboard.", "Files", FileNav;
    NewFile, "files.new", ["Primary+n"], "New file or folder", "Create a file, or a folder when the name ends with /, in the selected directory.", "Files", Files;
    DeleteFile, "files.delete", ["Primary+d"], "Delete file", "Delete the selected file after confirmation. Directories are refused. The selection moves to the next row in the folder, else the previous one, else the folder.", "Files", FileNav;
    NavDown, "nav.down", ["ArrowDown"], "Move down", "Select the next row.", "Navigation", Navigation;
    NavUp, "nav.up", ["ArrowUp"], "Move up", "Select the previous row.", "Navigation", Navigation;
    NavExpand, "nav.expand", ["ArrowRight"], "Expand", "Expand the selected node or descend into a folder.", "Navigation", Navigation;
    NavOpen, "nav.open", ["Enter"], "Open or select", "Open the selected node; in Sessions or Hosts, select that target.", "Navigation", Nav;
    NavCollapse, "nav.collapse", ["ArrowLeft"], "Collapse", "Collapse the node or go to its parent.", "Navigation", Navigation;
    ModeFiles, "mode.files", ["f"], "Files mode", "Browse project files.", "Navigation", Nav;
    ModeModules, "mode.modules", ["m"], "Modules mode", "Browse Julia modules and methods.", "Navigation", Nav;
    ModeSessions, "mode.sessions", ["s"], "Sessions mode", "Browse workspaces and agent sessions.", "Navigation", Nav;
    TogglePin, "files.pin", ["Shift+p"], "Pin or unpin preview", "Keep the selected file in preview while browsing. Unpin returns to the pinned file.", "Files", Files;
    ModeHosts, "mode.hosts", ["h"], "Hosts mode", "Browse backend hosts.", "Navigation", Nav;
    ModeProjects, "mode.projects", ["p"], "Projects mode", "Browse the shared workspace's projects with your sessions in them, and a Sandbox holding every other session.", "Navigation", Nav;
    ProjectsPlace, "projects.place", ["Primary+Shift+p"], "Place session", "Hold the session under the cursor to place it in a project; with one held, place it in the project under the cursor, or on the Sandbox take it out of its project. Escape lets it go.", "Navigation", Projects;
    ProjectsChat, "projects.chat", ["Primary+Enter"], "Project's chat", "Go to a chat of the project the cursor is on or inside: the one the cursor is on, else the one the window shows, else the first that runs on the hub. Where none runs, open the last ended one again; where it has none, ask to start one. On a place of a project, open the place as files in that chat.", "Navigation", Projects;
    ProjectsChatNew, "projects.chat_new", ["Primary+n"], "New chat", "Ask to start another chat, on the hub, for the project the cursor is on or inside, beside the ones it has.", "Navigation", Projects;
    ToggleHidden, "files.toggle_hidden", ["."], "Hidden files", "Show or hide dotfiles here or in the folder picker (a hidden folder can be a workspace root).", "Files", FilesOrPicker;
    SessionDestroy, "session.destroy", ["Primary+Shift+x"], "Destroy session", "Press twice to destroy the selected session, in Sessions and Projects mode; a project's chat is ended and stays under its project, where it can be opened again. On an ended chat, ask to delete it with its folder. Any other command cancels confirmation.", "Sessions", Session;
    OpenExternal, "file.open", ["Primary+o"], "Open externally", "Open HTML, video or an interactive document in the browser; Julia files open in Pluto.", "Files", File;
    OpenDocs, "file.docs", ["Primary+Shift+w"], "Open built docs", "Open the built documentation site for this file in the browser.", "Files", File;
    OpenExecute, "file.execute", ["Primary+Shift+g"], "Render and execute", "Render a Quarto document and execute its code chunks.", "Files", Quarto;
    Download, "files.download", ["Primary+Shift+d"], "Download file", "Download the selected file to the frontend machine.", "Files", FileNav;
    Upload, "files.upload", ["Primary+u"], "Upload files", "Choose local files to upload into the selected directory.", "Files", Files;
    RunFresh, "files.run_fresh", ["Primary+r"], "Run in fresh REPL", "Restart Julia in this project and run the selected Julia file. Existing REPL variables are cleared.", "Julia", Julia;
    RunCurrent, "files.run_current", ["Primary+Shift+r"], "Run in current REPL", "Run the selected Julia file using the current Julia session and its variables.", "Julia", Julia;
    ReplClear, "repl.clear", ["Ctrl+l"], "Clear scrollback", "Clear the displayed REPL output; Julia's variables remain.", "Julia", Repl;
    Paste, "input.paste", ["Ctrl+v", "Super+v", "Shift+Insert"], "Paste", "Paste the clipboard into this pane.", "Input", Pty;
    CopySelection, "agent.copy", ["Primary+Shift+c"], "Copy selection", "Copy selected agent output to the clipboard.", "Agent", Llm;
    CopyOneLine, "agent.copy_line", ["Primary+Shift+l"], "Copy as one line", "Copy selected agent output as one line: a line break the program made becomes a space, a word it cut at the width stays whole.", "Agent", Llm;
    PageNext, "preview.page_next", ["n", "PageDown"], "Next page", "Show the next page of the displayed document.", "Pages", Pages;
    PagePrev, "preview.page_prev", ["p", "PageUp"], "Previous page", "Show the previous page of the displayed document.", "Pages", Pages;
    PreviewPngReset, "preview.png.reset", ["r", "0"], "Fit image", "Reset zoom and pan to fit the image in the pane.", "Image", Image;
    PreviewPngZoomIn, "preview.png.zoom_in", ["Shift+ArrowUp", "+", "="], "Zoom in", "Enlarge the displayed image. Fit image restores the overview.", "Image", Image;
    PreviewPngZoomOut, "preview.png.zoom_out", ["Shift+ArrowDown", "-"], "Zoom out", "Reduce image zoom down to fit-to-pane.", "Image", Image;
    PreviewPngPanLeft, "preview.png.pan_left", ["ArrowLeft"], "Pan left", "Move across the zoomed image.", "Image", Image;
    PreviewPngPanRight, "preview.png.pan_right", ["ArrowRight"], "Pan right", "Move across the zoomed image.", "Image", Image;
    PreviewPngPanUp, "preview.png.pan_up", ["ArrowUp"], "Pan up", "Move across the zoomed image.", "Image", Image;
    PreviewPngPanDown, "preview.png.pan_down", ["ArrowDown"], "Pan down", "Move across the zoomed image.", "Image", Image;
    PreviewScalebarToggle, "preview.scalebar.toggle", ["Primary+s"], "Scalebar", "Toggle the physical scalebar, or enter the pixel size when scale is unknown.", "Image", Image;
    PreviewDraw, "preview.draw", ["d"], "Draw", "Turn drawing on or off over the shown image. Each row keeps its own drawing and drawing mode while you are in another row; closing the window loses every row's drawing.", "Image", Image;
    PreviewCanvas, "preview.canvas", ["Shift+d"], "Canvas", "Show or hide the row's canvas: a blank page to draw on. Each row keeps its own canvas and its drawing while you are in another row.", "Image", Preview;
    PreviewInkUndo, "preview.ink_undo", ["u", "Primary+z"], "Undo stroke", "While drawing is on over the shown image or the canvas is shown: remove the last stroke; right after a clear, bring the cleared strokes back.", "Image", Drawing;
    PreviewInkClear, "preview.ink_clear", ["Delete"], "Clear drawing", "While drawing is on over the shown image or the canvas is shown: clear the drawing.", "Image", Drawing;
    ReturnNav, "view.return_nav", ["Escape"], "Return to navigation", "Move focus back to the navigation tree.", "View", Reading;
    CopyCode, "preview.copy_code", ["Primary+y"], "Copy code blocks", "Copy the displayed markdown code blocks to the clipboard.", "Text", Text;
    PreviewCopySelection, "preview.copy_selection", ["Primary+c", "Primary+Shift+c"], "Copy selection", "Copy selected preview text, or the words selected on a PDF page, to the clipboard.", "Text", CopyText;
    CaptureRegion, "preview.capture", ["Primary+Shift+a"], "Send visible region", "Crop the visible image region and attach it to the agent input.", "Image", Image;
    CopyRegion, "preview.capture_copy", ["Primary+c"], "Copy the region's line", "Crop the visible image region and copy a line of text that names the cropped picture (a file on the computer that runs the session) to the clipboard; nothing is sent to the agent.", "Image", Image;
    EditFile, "preview.edit", ["Primary+e"], "Edit", "Edit the displayed file or its concept annotation.", "Text", PreviewFile;
    ScrollPageUp, "view.page_up", ["PageUp"], "Scroll up", "Scroll back through this pane.", "Scroll", PageScroll;
    ScrollPageDown, "view.page_down", ["PageDown"], "Scroll down", "Scroll forward through this pane.", "Scroll", PageScroll;
    PreviewUp, "preview.up", ["ArrowUp"], "Scroll up one line", "Move up through the displayed text.", "Text", Text;
    PreviewDown, "preview.down", ["ArrowDown"], "Scroll down one line", "Move down through the displayed text.", "Text", Text;
    PreviewStart, "preview.start", ["Home"], "Document start", "Scroll to the beginning of the displayed text.", "Text", Text;
    ChatLatest, "chat.latest", ["End"], "Newest message", "Return the Chat drawer to the newest message and follow it.", "Chat", Chat;
    ChatMarkOlder, "chat.mark_older", ["ArrowUp"], "Older message", "Mark the next older message in the Chat drawer, or the newest when none is marked; the view eases to show it. A marked message taller than the drawer scrolls to its top first.", "Chat", Chat;
    ChatMarkNewer, "chat.mark_newer", ["ArrowDown"], "Newer message", "Mark the next newer message in the Chat drawer, or the newest when none is marked; the view eases to show it. A marked message taller than the drawer scrolls to its end first.", "Chat", Chat;
    ChatThreadOpen, "chat.thread_open", ["ArrowRight"], "Open thread", "Open the marked message's thread in the Chat drawer, showing its parent and replies; Escape closes it.", "Chat", Chat;
    ChatThreadClose, "chat.thread_close", ["ArrowLeft"], "Close thread", "Close the open thread in the Chat drawer, as Escape does; only while the draft is empty.", "Chat", Chat;
    ChatOpenImage, "chat.open_image", ["Primary+o"], "Open picture", "Open the marked message's first picture in the preview pane; a click on a picture opens that one.", "Chat", Chat;
    ChatCopySelection, "chat.copy_selection", ["Primary+c", "Primary+Shift+c"], "Copy selection", "Copy the text selected in a Chat message, or the marked message's text when none is selected.", "Chat", Chat;
    ChatSend, "chat.send", ["Enter"], "Post", "Post the chat draft to its channel as you, from your Slack account (an older Ship of Tools posts it as the Slack app, under the name in settings.toml); the draft stays until the post is made.", "Chat", Chat;
    ChatPostFile, "chat.post_file", ["Primary+u"], "Post previewed file", "Post the file the preview shows to the chat channel, with the draft as its comment; the draft stays until the file is posted.", "Chat", Chat;
    ChatSetup, "chat.setup", ["Primary+Shift+k"], "Choose channel", "Choose this project's Slack channel from a list, or set it to none; Enter picks, Escape closes. In this Help list, Enter on this action opens the manual page Setting up Slack.", "Chat", Chat;
    ChatNewline, "chat.newline", ["Shift+Enter"], "Insert newline", "Continue the chat draft on another line.", "Chat", Chat;
    PreviewEnd, "preview.end", ["End"], "Document end", "Scroll to the end of the displayed text.", "Text", Text;
    PreviewHalfUp, "preview.half_up", ["Ctrl+u"], "Half page up", "Scroll up half a pane.", "Text", HalfScroll;
    PreviewHalfDown, "preview.half_down", ["Ctrl+d"], "Half page down", "Scroll down half a pane.", "Text", HalfScroll;
    HelpUp, "help.up", ["ArrowUp"], "Previous action", "Previous action in the Help drawer.", "Help", Help;
    HelpDown, "help.down", ["ArrowDown"], "Next action", "Next action in the Help drawer.", "Help", Help;
    HelpPageUp, "help.page_up", ["PageUp"], "Previous actions", "Previous actions in the Help drawer.", "Help", Help;
    HelpPageDown, "help.page_down", ["PageDown"], "Next actions", "Next actions in the Help drawer.", "Help", Help;
    HelpScope, "help.scope", ["Tab"], "This pane or all panes", "This pane or all panes in the Help drawer.", "Help", Help;
    HelpManual, "help.manual", ["Enter"], "Open manual", "Open manual in the Help drawer.", "Help", Help;
    HelpCheatSheet, "help.cheatsheet", ["Primary+p"], "Print cheat sheet", "Write a printable page of every listed action and its loaded shortcuts, and open it in the browser (print or save as PDF there).", "Help", Help;
    HelpClose, "help.close", ["Escape"], "Return to work", "Return to work in the Help drawer.", "Help", Help;
    DeleteConfirm, "files.confirm_delete", ["y", "Shift+y"], "Confirm deletion", "Delete the file named in the confirmation prompt, or the ended chat with its folder. Any other key cancels.", "Input", DeleteConfirm;
    ProjectsChatClaude, "projects.chat_claude", ["Enter"], "Start with Claude", "Start the project's chat with Claude Code. Any key the question does not name cancels.", "Input", ChatStart;
    ProjectsChatCodex, "projects.chat_codex", ["Primary+Enter"], "Start with Codex", "Start the project's chat with Codex. Any key the question does not name cancels.", "Input", ChatStart;
    ProjectsOpenPlace, "projects.open_place", ["y", "Shift+y"], "Open the place", "Open the place whose whole address the question shows. Any other key leaves it unopened.", "Input", PlaceOpen;
    DiscardConfirm, "edit.confirm_discard", ["y", "Shift+y", "Escape", "Primary+e"], "Discard edits", "Discard unsaved edits and close the editor. Another key returns to editing.", "Editor", DiscardConfirm;
    StaleReload, "edit.reload", ["r", "Shift+r"], "Reload from disk", "Discard this edit buffer and reload the externally changed file.", "Editor", StaleEdit;
    StaleKeep, "edit.keep", ["k", "Shift+k"], "Keep editing", "Dismiss the external-change warning and continue editing.", "Editor", StaleEdit;
    EditUndo, "edit.undo", ["Ctrl+z", "Super+z"], "Undo", "Undo in the editor.", "Editor", Edit;
    EditRedo, "edit.redo", ["Ctrl+y", "Super+Shift+z"], "Redo", "Redo in the editor.", "Editor", Edit;
    EditCopy, "edit.copy", ["Ctrl+c", "Super+c"], "Copy selection", "Copy selection in the editor.", "Editor", Edit;
    EditCut, "edit.cut", ["Ctrl+x", "Super+x"], "Cut selection", "Cut selection in the editor.", "Editor", Edit;
    EditPaste, "edit.paste", ["Ctrl+v", "Super+v", "Shift+Insert"], "Paste", "Paste in the editor.", "Editor", Edit;
    EditNewline, "edit.newline", ["Enter"], "Insert newline", "Insert newline in the editor.", "Editor", Edit;
    EditBackspace, "edit.backspace", ["Backspace"], "Delete previous character", "Delete previous character in the editor.", "Editor", Edit;
    EditDelete, "edit.delete", ["Delete"], "Delete next character", "Delete next character in the editor.", "Editor", Edit;
    EditLeft, "edit.left", ["ArrowLeft", "Shift+ArrowLeft"], "Move left", "Move the editor cursor. Hold Shift to extend the selection.", "Editor", Edit;
    EditRight, "edit.right", ["ArrowRight", "Shift+ArrowRight"], "Move right", "Move the editor cursor. Hold Shift to extend the selection.", "Editor", Edit;
    EditUp, "edit.up", ["ArrowUp", "Shift+ArrowUp"], "Move up", "Move the editor cursor up one row as shown on screen, keeping its column across shorter rows. Hold Shift to extend the selection.", "Editor", Edit;
    EditDown, "edit.down", ["ArrowDown", "Shift+ArrowDown"], "Move down", "Move the editor cursor down one row as shown on screen, keeping its column across shorter rows. Hold Shift to extend the selection.", "Editor", Edit;
    EditHome, "edit.home", ["Home", "Shift+Home"], "Line start", "Move the editor cursor. Hold Shift to extend the selection.", "Editor", Edit;
    EditEnd, "edit.end", ["End", "Shift+End"], "Line end", "Move the editor cursor. Hold Shift to extend the selection.", "Editor", Edit;
    EditPageUp, "edit.page_up", ["PageUp", "Shift+PageUp"], "Page up", "Move the editor cursor up a third of the pane's rows, by rows as shown on screen. Hold Shift to extend the selection.", "Editor", Edit;
    EditPageDown, "edit.page_down", ["PageDown", "Shift+PageDown"], "Page down", "Move the editor cursor down a third of the pane's rows, by rows as shown on screen. Hold Shift to extend the selection.", "Editor", Edit;
    EditStart, "edit.start", ["Ctrl+Home", "Shift+Ctrl+Home"], "Document start", "Move the editor cursor. Hold Shift to extend the selection.", "Editor", Edit;
    EditFinish, "edit.finish", ["Ctrl+End", "Shift+Ctrl+End"], "Document end", "Move the editor cursor. Hold Shift to extend the selection.", "Editor", Edit;
    EditExit, "edit.exit", ["Primary+e"], "Stop editing", "Stop editing as Escape does: the editor closes, or asks first when there are unsaved edits.", "Editor", Edit;
    EditSave, "edit.save", ["Ctrl+s", "Super+s"], "Save edits", "Save the current file or concept annotation.", "Editor", Edit;
    Cancel, "input.cancel", ["Escape"], "Cancel or close", "Cancel the current input. Unsaved edits require confirmation.", "Input", Modal;
    Confirm, "input.confirm", ["Enter"], "Confirm input", "Submit the entered filename or value.", "Input", Prompt;
    ReplInterrupt, "repl.interrupt", ["Ctrl+c"], "Interrupt or clear input", "Interrupt the current evaluation, or clear the input when Julia is idle.", "Julia", Repl;
    ReplHistoryPrev, "repl.history_prev", ["ArrowUp"], "Previous input", "Recall the previous Julia input.", "Julia", Repl;
    ReplHistoryNext, "repl.history_next", ["ArrowDown"], "Next input", "Recall the next Julia input.", "Julia", Repl;
    PickerParent, "picker.parent", ["Backspace"], "Parent folder", "Go to the parent folder in the new-session picker.", "Picker", Picker;
    ReplSubmit, "repl.submit", ["Enter"], "Evaluate", "Evaluate the current Julia input.", "Julia", Repl;
    ReplNewline, "repl.newline", ["Shift+Enter"], "Insert newline", "Continue the Julia input on another line.", "Julia", Repl;
    // Last, so an action a person binds to one of these chords wins it in its own pane (`resolve` takes the first), and the
    // Queue after the quit, so a keys file that still gives the quit `Ctrl+q` closes the window with it.
    ProjectsToggle, "projects.toggle", ["Primary+p"], "Projects mode, in and out", "Go into Projects mode from any pane, and out of it again: back to the mode the shown session was in and to the pane that had the keys. In the Help drawer the chord prints the cheat sheet.", "Window", Global;
    Quit, "quit", ["Ctrl+Shift+q"], "Quit SoT", "Close the window from any pane, asking whether to keep the daemon and sessions running.", "Navigation", Quit;
    QueueToggle, "queue.toggle", ["Ctrl+q"], "Queue", "Show the questions that wait on you, from any pane: the shown session's, again for every session's, again to close it and give the keys back to the pane that had them. Where the window cannot show the page, the status line says why.", "Window", Global;
    // The Projects page's, which the page runs.
    OverviewQueue, "overview.queue", ["q"], "Open or close the Queue", "In the overview: open or close the drawer with the questions that wait on you.", "Overview", Overview;
    OverviewTasks, "overview.tasks", ["t"], "Task list", "In the overview: open or close the drawer with your tasks.", "Overview", Overview;
    OverviewNewTask, "overview.new_task", ["n"], "New task", "In the overview: write a new task, in the project shown or in the task list.", "Overview", Overview;
    OverviewKeys, "overview.keys", ["?"], "Keys of the page", "In the overview: show or hide the page's own list of its keys.", "Overview", Overview;
    OverviewTaskDone, "overview.task_done", ["Space", "x"], "Task done", "In the overview: mark the task that has the keys as done, or a done one as open.", "Overview", Overview;
    QueueNext, "queue.next", ["Ctrl+ArrowDown"], "Next question", "In the Queue: go to the next question's card.", "Queue", Queue;
    QueuePrevious, "queue.previous", ["Ctrl+ArrowUp"], "Previous question", "In the Queue: go to the card of the question before.", "Queue", Queue;
    QueuePageOpen, "queue.page.open", ["Ctrl+ArrowRight"], "Open decision page", "In the Queue: show the decision page of the card that has the keys.", "Queue", Queue;
    QueueDismiss, "queue.dismiss", ["d"], "Dismiss question", "In the Queue: dismiss the question that has the keys; its session is told to drop it.", "Queue", Queue;
    QueuePageClose, "queue.page.close", ["Ctrl+ArrowLeft"], "Close decision page", "In the Queue: close the decision page.", "Queue", QueuePage;
    QueuePageLineDown, "queue.page.line_down", ["ArrowDown"], "Decision page down one line", "In the Queue: scroll the decision page down one line.", "Queue", QueuePage;
    QueuePageLineUp, "queue.page.line_up", ["ArrowUp"], "Decision page up one line", "In the Queue: scroll the decision page up one line.", "Queue", QueuePage;
    QueuePagePageDown, "queue.page.page_down", ["PageDown", "Space"], "Decision page down", "In the Queue: scroll the decision page down one screen.", "Queue", QueuePage;
    QueuePagePageUp, "queue.page.page_up", ["PageUp", "Shift+Space"], "Decision page up", "In the Queue: scroll the decision page up one screen.", "Queue", QueuePage;
}

impl Action {
    /// Whether the action goes on acting while its key is held: a move, a scroll, a zoom, a pan, an edit's typing. Every other
    /// action acts once, on the press; its repeats are the window's too and do nothing (`route_key_layers`), so a held window
    /// chord never reaches the program in a pane as its own key.
    pub fn repeats(self) -> bool {
        use Action::*;
        matches!(self,
            ScrollLineUp | ScrollLineDown | ScrollPageUp | ScrollPageDown | TableLeft | TableRight | NavDown | NavUp
            | PreviewPngZoomIn | PreviewPngZoomOut | PreviewPngPanLeft | PreviewPngPanRight | PreviewPngPanUp | PreviewPngPanDown
            | PageNext | PagePrev | ReplInterrupt | PreviewUp | PreviewDown | PreviewHalfUp | PreviewHalfDown | ChatMarkOlder | ChatMarkNewer | ChatNewline | WidgetsDown | WidgetsUp | WidgetsNext | WidgetsPrev
            | HelpUp | HelpDown | HelpPageUp | HelpPageDown | ReplHistoryPrev | ReplHistoryNext | ReplNewline
            | EditUndo | EditRedo | EditCut | EditPaste | EditNewline | EditBackspace | EditDelete | EditLeft | EditRight
            | EditUp | EditDown | EditHome | EditEnd | EditPageUp | EditPageDown | EditStart | EditFinish)
    }
}

/// Whether a key's character is a letter, past ASCII too: its small form is not its capital. The Projects page has the same rule.
fn is_letter(key: &str) -> bool {
    key.to_lowercase() != key.to_uppercase()
}

/// Modifier identity is independent of the OS glyph used to display it.
/// The US layout's shifted symbol for an unshifted printable key. Consulted
/// only when a platform hands over the unshifted key while Shift is held with
/// a modifier (Windows under Ctrl/Alt); see `Chord::matches_input`.
fn us_shifted(base: &str) -> Option<&'static str> {
    sot_webview::US_SHIFTED.iter().find(|(b, _)| *b == base).map(|(_, s)| *s)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Chord {
    ctrl: bool,
    alt: bool,
    shift: bool,
    super_: bool,
    key: ChordKey,
}
#[derive(Debug, Clone, PartialEq, Eq)]
enum ChordKey {
    Char(String),
    Named(NamedKey),
}
impl Chord {
    fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let (mods, key) = if s == "+" {
            ("", "+")
        } else if let Some(m) = s.strip_suffix("++") {
            (m, "+")
        } else {
            s.rsplit_once('+').unwrap_or(("", s))
        };
        let mut chord = Self {
            ctrl: false,
            alt: false,
            shift: false,
            super_: false,
            key: if key.chars().count() == 1 {
                ChordKey::Char(key.into())
            } else {
                ChordKey::Named(named_key_from_str(key)?)
            },
        };
        for m in mods.split('+').filter(|s| !s.is_empty()) {
            match m.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => chord.ctrl = true,
                "alt" | "option" | "meta" => chord.alt = true, // legacy Meta alias
                "shift" => chord.shift = true,
                "super" | "cmd" | "command" | "win" => chord.super_ = true,
                "primary" => {
                    if cfg!(target_os = "macos") {
                        chord.super_ = true
                    } else {
                        chord.ctrl = true
                    }
                }
                _ => return None,
            }
        }
        // A bare capital letter is a shifted action (r and R stay distinct).
        if chord.is_bare_text() && is_letter(key) && key.to_lowercase() != key {
            chord.shift = true;
        }
        Some(chord)
    }
    /// The chord in the web view's neutral form, or none where the view cannot take its key from the page (Enter, Tab, Space, a
    /// letter past ASCII) or the chord is bare text, which a page must keep.
    fn to_view(&self) -> Option<sot_webview::Chord> {
        use sot_webview::{Arrow, ChordKey as ViewKey};
        let key = match &self.key {
            ChordKey::Char(s) => ViewKey::Char(sot_webview::unshifted(s.chars().next().filter(char::is_ascii_graphic)?.to_ascii_lowercase())),
            ChordKey::Named(NamedKey::ArrowLeft) => ViewKey::Arrow(Arrow::Left),
            ChordKey::Named(NamedKey::ArrowRight) => ViewKey::Arrow(Arrow::Right),
            ChordKey::Named(NamedKey::ArrowUp) => ViewKey::Arrow(Arrow::Up),
            ChordKey::Named(NamedKey::ArrowDown) => ViewKey::Arrow(Arrow::Down),
            ChordKey::Named(NamedKey::Escape) => ViewKey::Escape,
            ChordKey::Named(named) => ViewKey::Function(function_number(*named)?),
        };
        // a symbol typed with Shift names its unshifted key and holds Shift (`?` is `/` with Shift), as the engines report it
        let shift = self.shift || matches!(&self.key, ChordKey::Char(s) if s.chars().next().is_some_and(|c| sot_webview::unshifted(c) != c));
        (!self.is_bare_text()).then_some(sot_webview::Chord { ctrl: self.ctrl, alt: self.alt, shift, super_: self.super_, key })
    }
    /// No Ctrl/Alt/Super and a printable key: pressing it TYPES a character.
    /// Such a chord (a user override like `help.toggle = "?"`) must never
    /// fire where the pane consumes typed text -- the old keymap's
    /// "nav-focus-gated so it stays literal text in the pty/editor/prompts"
    /// invariant, kept in the resolver so Help's labels agree with dispatch.
    fn is_bare_text(&self) -> bool {
        !self.ctrl && !self.alt && !self.super_ && matches!(self.key, ChordKey::Char(_))
    }
    fn matches_input(&self, key: &Key, base: Option<&Key>, m: Modifiers) -> bool {
        self.matches_input_on(key, base, m, cfg!(target_os = "macos"))
    }
    /// `mac` is threaded through as a plain argument (not read from `cfg!`
    /// inline) so tests can exercise the macOS-only branch below from any
    /// host; the one production call site above always passes the real OS.
    fn matches_input_on(&self, key: &Key, base: Option<&Key>, m: Modifiers, mac: bool) -> bool {
        if (self.ctrl, self.alt, self.super_) != (m.ctrl, m.alt, m.super_) {
            return false;
        }
        match (&self.key, key) {
            (ChordKey::Named(n), Key::Named(k)) => n == k && self.shift == m.shift,
            (ChordKey::Char(c), _) => {
                let letter = is_letter(c);
                if (letter || self.shift) && self.shift != m.shift {
                    return false;
                }
                let same = |k: &Key| {
                    matches!(k, Key::Character(s) if
                    if letter { s.to_lowercase() == c.to_lowercase() } else { s.as_str() == c })
                };
                // Windows delivers the UNSHIFTED printable while Ctrl/Alt/Super is
                // held (Character("/") for Ctrl+Shift+/), so a punctuation chord
                // spelled with its shifted symbol ("Ctrl+?") never sees that
                // character there (field, 2026-09-06: the shipped Ctrl+? could not
                // fire on any Windows box). When Shift is held with a modifier,
                // read the delivered base through the US layout's shifted pairs --
                // the one piece of layout knowledge this file carries, used only
                // on this path: a directly delivered "?" already matched above.
                let shifted_base = !letter && m.shift && (m.ctrl || m.alt || m.super_);
                if same(key) {
                    // Ctrl+Shift+/ on Windows arrives as "/": it was typed as "?",
                    // so the unshifted chord "Ctrl+/" must not claim it.
                    return !(shifted_base && !self.shift && us_shifted(c).is_some());
                }
                if shifted_base {
                    let as_shifted = |k: &Key| {
                        matches!(k, Key::Character(s) if us_shifted(s.as_str()) == Some(c.as_str()))
                    };
                    if as_shifted(key) || base.is_some_and(as_shifted) {
                        return true;
                    }
                }
                // Option may transform a letter on macOS. Explicit shifted base
                // punctuation (Ctrl+Shift+/) also uses the layout's unmodified key.
                // Never treat an unshifted '=' as '+' through this fallback.
                if (letter && (m.ctrl || m.alt || m.super_) || self.shift) && base.is_some_and(same) {
                    return true;
                }
                // macOS-only: Option also transforms many non-letter keys
                // (Option+= delivers "≠", base "="), so a symbol chord like
                // Alt+= can only fire there by reading the layout base too.
                // Gated to macOS: a US-International Linux layout delivers
                // Alt+AltGr+= as "×" (base "=", alt set, no shift) and must
                // keep typing "×", not fire Alt+= -- verified against
                // installed XKB data, not a hypothetical. `m.shift ==
                // self.shift` keeps the existing "Alt+= must not claim
                // Alt+Shift+=" guarantee.
                mac && !letter && m.alt && m.shift == self.shift && base.is_some_and(same)
            }
            _ => false,
        }
    }
    #[cfg(test)]
    fn matches(&self, key: &Key, ctrl: bool, alt: bool, shift: bool) -> bool {
        self.matches_input(
            key,
            None,
            Modifiers {
                ctrl,
                alt,
                shift,
                super_: false,
            },
        )
    }
    fn label(&self, mac: bool) -> String {
        let key = match &self.key {
            // A letter key is written small, however a binding spells it: a capital reads as Shift.
            ChordKey::Char(s) => s.to_lowercase(),
            ChordKey::Named(n) => match n {
                NamedKey::ArrowUp => "↑".into(),
                NamedKey::ArrowDown => "↓".into(),
                NamedKey::ArrowLeft => "←".into(),
                NamedKey::ArrowRight => "→".into(),
                NamedKey::Escape => "Esc".into(),
                NamedKey::PageUp => "PgUp".into(),
                NamedKey::PageDown => "PgDn".into(),
                _ => format!("{n:?}"),
            },
        };
        chord_words(Modifiers { ctrl: self.ctrl, alt: self.alt, shift: self.shift, super_: self.super_ }, key, mac)
    }
}

/// A chord in the words the key tables use: its held modifiers in the order Ctrl, Alt, Shift, Super (Win on Windows;
/// glyphs, with nothing between the parts, on a Mac), then the key's own words. The one place those words are made, for
/// a binding's label and for the last-key cell.
pub(in crate::ui) fn chord_words(m: Modifiers, key: String, mac: bool) -> String {
    let mut parts = Vec::new();
    for (set, name, glyph) in [
        (m.ctrl, "Ctrl", "⌃"),
        (m.alt, "Alt", "⌥"),
        (m.shift, "Shift", "⇧"),
        (m.super_, if cfg!(windows) { "Win" } else { "Super" }, "⌘"),
    ] {
        if set {
            parts.push(if mac { glyph.into() } else { name.into() });
        }
    }
    parts.push(key);
    parts.join(if mac { "" } else { "+" })
}

#[derive(Debug, Clone)]
pub struct KeyBindings {
    chords: HashMap<Action, Vec<Chord>>,
}
impl KeyBindings {
    pub fn defaults() -> Self {
        let mut b = Self {
            chords: ACTIONS
                .iter()
                .map(|s| {
                    (
                        s.action,
                        s.defaults
                            .iter()
                            .map(|k| Chord::parse(k).expect("invalid default keybinding"))
                            .collect(),
                    )
                })
                .collect(),
        };
        // F11 fullscreen is claimed by macOS Mission Control ("Show
        // Desktop"); add the Mac convention as an extra chord rather than
        // replacing F11 (which still works when the owner has that Mission
        // Control shortcut off). Every other OS keeps F11 alone.
        if cfg!(target_os = "macos") {
            b.chords
                .get_mut(&Action::ToggleFullscreen)
                .expect("ToggleFullscreen is in ACTIONS")
                .push(Chord::parse("Ctrl+Super+f").expect("valid default keybinding"));
            // Finding 4, v0.6.5 macOS field report: Cmd+Shift+/ -- this
            // action's cross-platform "Primary+?" default, spelled out on
            // macOS -- is the SYSTEM'S OWN "Show Help menu" shortcut, on
            // by default; it never reaches the app at all, which is why
            // the field report's key log showed zero such events.
            // REPLACE the default here (never add to it) with the bare
            // Cmd+/, which nothing else on the system claims.
            b.chords.insert(
                Action::ToggleHelp,
                vec![Chord::parse("Cmd+/").expect("valid default keybinding")],
            );
        }
        b
    }
    pub fn load_layered() -> Self {
        let mut b = Self::defaults();
        if let Some(path) = find_config_file("SOT_KEYBINDINGS", "keybindings.toml") {
            match fs::read_to_string(&path) {
                Ok(text) => b.merge_text(&text),
                Err(e) => {
                    tracing::warn!(path = %path.display(), error = %e, "cannot read keybindings")
                }
            }
        }
        b
    }
    pub fn merge_text(&mut self, text: &str) {
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
                continue;
            }
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let Some(action) = Action::parse(name) else {
                tracing::warn!(line = i + 1, %name, "unknown keybinding action");
                continue;
            };
            let keys = parse_value(without_comment(value));
            let parsed: Option<Vec<_>> = keys.iter().map(|s| Chord::parse(s)).collect();
            let scope = action.spec().scope;
            match parsed {
                Some(mut chords) if !chords.is_empty() => {
                    let given = chords.len();
                    chords.retain(|c| scope.in_title().is_none() || !page_keys::is_fixed(scope, &c.in_page()));
                    if chords.len() < given {
                        tracing::warn!(line = i + 1, %name, "a key the Projects page keeps for itself is not bound to this action");
                    }
                    if !chords.is_empty() {
                        self.chords.insert(action, chords);
                    }
                }
                _ => {
                    tracing::warn!(line = i + 1, %name, "invalid keybinding; keeping previous binding")
                }
            }
        }
    }
    /// Catalog order is dispatch precedence. Help filters with the same predicate.
    /// `literal_text`: the focused pane consumes typed characters (agent,
    /// terminal, Julia input, editor, prompts, Help search), so a chord that
    /// is just a printable key stays text there -- see `Chord::is_bare_text`.
    pub fn resolve(
        &self,
        key: &Key,
        base: Option<&Key>,
        m: Modifiers,
        literal_text: bool,
        allowed: impl Fn(Action) -> bool,
    ) -> Option<Action> {
        ACTIONS
            .iter()
            .find(|s| {
                allowed(s.action)
                    && self.chords[&s.action]
                        .iter()
                        .any(|c| !(literal_text && c.is_bare_text()) && c.matches_input(key, base, m))
            })
            .map(|s| s.action)
    }
    /// Only advertise chords this action actually wins in the current context.
    pub fn active_labels(&self, action: Action, literal_text: bool, allowed: impl Fn(Action) -> bool) -> Vec<String> {
        self.chords[&action]
            .iter()
            .filter(|c| {
                let key = match &c.key {
                    ChordKey::Char(s) => Key::Character(s.clone().into()),
                    ChordKey::Named(n) => Key::Named(*n),
                };
                self.resolve(
                    &key,
                    Some(&key),
                    Modifiers {
                        ctrl: c.ctrl,
                        alt: c.alt,
                        shift: c.shift,
                        super_: c.super_,
                    },
                    literal_text,
                    &allowed,
                ) == Some(action)
            })
            .map(|c| c.label(cfg!(target_os = "macos")))
            .collect()
    }
    pub fn labels(&self, action: Action) -> String {
        self.labels_for(action, cfg!(target_os = "macos"))
    }
    pub fn labels_for(&self, action: Action, mac: bool) -> String {
        self.chords[&action]
            .iter()
            .map(|c| c.label(mac))
            .collect::<Vec<_>>()
            .join(" / ")
    }
    /// The chords of `action` a web view takes from its page, resolved as the window's own are: `Primary` is already Ctrl or
    /// Command, and an override reaches the view.
    pub fn view_chords(&self, action: Action) -> Vec<sot_webview::Chord> {
        self.view_chords_where(|a| a == action)
    }
    /// The chords of every action `allowed` takes, in the catalog's order, so a view takes only what the one decider
    /// (`Context::allows`) lets a key run. A chord two actions share (Escape: undo a layer, leave the pane) is one chord of
    /// the view, at its first place.
    pub fn view_chords_where(&self, allowed: impl Fn(Action) -> bool) -> Vec<sot_webview::Chord> {
        let mut chords: Vec<sot_webview::Chord> = Vec::new();
        for chord in ACTIONS.iter().filter(|s| allowed(s.action)).flat_map(|s| self.chords[&s.action].iter().filter_map(Chord::to_view)) {
            if !chords.contains(&chord) {
                chords.push(chord);
            }
        }
        chords
    }
    /// The keys and modifiers of every chord of `action`, as a press of them reads, for the fixtures.
    #[cfg(test)]
    pub(in crate::ui) fn presses_of(&self, action: Action) -> Vec<(Key, Modifiers)> {
        self.chords[&action].iter().map(|c| {
            let key = match &c.key { ChordKey::Char(s) => Key::Character(s.as_str().into()), ChordKey::Named(n) => Key::Named(*n) };
            (key, Modifiers { ctrl: c.ctrl, alt: c.alt, shift: c.shift, super_: c.super_ })
        }).collect()
    }
    pub fn first_label(&self, action: Action) -> String {
        self.chords[&action]
            .first()
            .map(|c| c.label(cfg!(target_os = "macos")))
            .unwrap_or_default()
    }
    /// How many chords `action` holds on this system, a platform's own defaults included (macOS adds `Ctrl+Super+f`
    /// for fullscreen).
    #[cfg(test)]
    pub(in crate::ui) fn chord_count(&self, action: Action) -> usize {
        self.chords[&action].len()
    }
    #[cfg(test)]
    fn matches(&self, action: Action, key: &Key, ctrl: bool, alt: bool, shift: bool) -> bool {
        self.chords[&action]
            .iter()
            .any(|c| c.matches(key, ctrl, alt, shift))
    }
}
fn function_number(key: NamedKey) -> Option<u8> {
    use NamedKey::*;
    [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12].iter().position(|f| *f == key).map(|i| i as u8 + 1)
}
pub(in crate::ui) fn named_key_from_str(s: &str) -> Option<NamedKey> {
    Some(match s {
        "Tab" => NamedKey::Tab,
        "Enter" | "Return" => NamedKey::Enter,
        "Escape" | "Esc" => NamedKey::Escape,
        "Space" => NamedKey::Space,
        "Backspace" => NamedKey::Backspace,
        "Insert" => NamedKey::Insert,
        "Delete" => NamedKey::Delete,
        "ArrowUp" | "Up" => NamedKey::ArrowUp,
        "ArrowDown" | "Down" => NamedKey::ArrowDown,
        "ArrowLeft" | "Left" => NamedKey::ArrowLeft,
        "ArrowRight" | "Right" => NamedKey::ArrowRight,
        "PageUp" => NamedKey::PageUp,
        "PageDown" => NamedKey::PageDown,
        "Home" => NamedKey::Home,
        "End" => NamedKey::End,
        "F1" => NamedKey::F1,
        "F2" => NamedKey::F2,
        "F3" => NamedKey::F3,
        "F4" => NamedKey::F4,
        "F5" => NamedKey::F5,
        "F6" => NamedKey::F6,
        "F7" => NamedKey::F7,
        "F8" => NamedKey::F8,
        "F9" => NamedKey::F9,
        "F10" => NamedKey::F10,
        "F11" => NamedKey::F11,
        "F12" => NamedKey::F12,
        _ => return None,
    })
}

fn without_comment(value: &str) -> &str {
    let mut quote = None;
    for (i, c) in value.char_indices() {
        if Some(c) == quote {
            quote = None;
        } else if quote.is_none() && matches!(c, '\'' | '"') {
            quote = Some(c);
        } else if c == '#' && quote.is_none() {
            return &value[..i];
        }
    }
    value
}

/// Pull a value off the right of `key = ...`. Supports a single quoted
/// string (`"Alt+="`), a bare token (`Alt+=`), or a list (`["a", "b"]`).
/// Returns each chord string with its quotes stripped.
fn parse_value(v: &str) -> Vec<String> {
    let v = v.trim();
    if let Some(inner) = v.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let mut values = Vec::new();
        let mut quote = None;
        let mut start = 0;
        for (i, c) in inner.char_indices() {
            if Some(c) == quote {
                quote = None;
            } else if quote.is_none() && matches!(c, '\'' | '"') {
                quote = Some(c);
            } else if c == ',' && quote.is_none() {
                values.push(strip_quotes(inner[start..i].trim()));
                start = i + 1;
            }
        }
        if !inner[start..].trim().is_empty() {
            values.push(strip_quotes(inner[start..].trim()));
        }
        values
    } else {
        vec![strip_quotes(v)]
    }
}

/// The texts that write a letter key in capitals after a modifier (`Ctrl+Shift+K`, `Cmd+C`, `⌘Q`): a key letter is written
/// small, since a capital reads as Shift, and a named key (`Enter`, `Esc`) keeps its form. The rule every screen's words are
/// held to.
#[cfg(test)]
pub(in crate::ui) fn key_name_capitals(texts: &[String]) -> Vec<String> {
    let capital = |after: &str| {
        let mut c = after.chars();
        c.next().is_some_and(|c| c.is_ascii_uppercase()) && !c.next().is_some_and(char::is_alphanumeric)
    };
    let found = |text: &str| {
        text.match_indices('+').any(|(at, _)| text[..at].ends_with(char::is_alphanumeric) && capital(&text[at + 1..]))
            || text.char_indices().any(|(at, c)| "⌃⌥⇧⌘".contains(c) && capital(&text[at + c.len_utf8()..]))
    };
    let mut hits: Vec<String> = texts.iter().filter(|t| found(t)).cloned().collect();
    hits.dedup();
    hits
}

#[path = "page_keys.rs"]
mod page_keys;

#[cfg(test)]
#[path = "keybindings_tests.rs"]
mod tests;
