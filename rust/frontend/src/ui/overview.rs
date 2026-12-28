//! The Projects mode's overview: the Projects page of the hub's own release, shown on the right side of the window and told
//! which row the tree's cursor is on; and the Queue, which is the same page in the same place, told `queue`. The owner holds what the window knows of it (what the hub answered for the page, the
//! address the view holds and the fragment last given, whether a view stands, what has been said since the mode was entered)
//! and returns what to do; it draws nothing and touches no view. No `impl State` lives here (`overview_drive.rs`).

use crate::ui::nav::{is_of_project, TreeRow};
use crate::ui::release_page::ReleasePage;
pub(in crate::ui) use crate::ui::release_page::{escape, Effect, Page};
use crate::ui::PaneFocus;
use ratatui::layout::Rect;

#[derive(Default)]
pub(in crate::ui) struct Overview {
    /// The page and the view that holds it.
    held: ReleasePage,
    /// Why no overview shows, as last said since the mode was entered.
    said: Option<String>,
    /// The overview had the keys at the last look.
    keys: bool,
    /// The right side was the overview's when the window last looked: a focus on the preview is then the overview's.
    up: bool,
    /// The Queue, while its key has it open.
    queue: Option<Queue>,
}

/// The Queue as its key opened it: the page in the overview's place in any mode, with the keys, until they go elsewhere.
struct Queue {
    /// The one session whose questions it shows, by its workspace id, or another computer's by its handle; `None` for every session's.
    session: Option<String>,
    /// The pane that had the keys, which closing gives them back to. What is beneath is laid out meanwhile as if it still had them.
    pane: PaneFocus,
}

impl Overview {
    /// The hub is asked for its page again (`ReleasePage::asked`).
    pub(in crate::ui) fn asked(&mut self) {
        self.held.asked();
    }

    /// The hub's answer (`ReleasePage::told`).
    #[must_use]
    pub(in crate::ui) fn told(&mut self, page: Page) -> Option<Effect> {
        self.held.told(page)
    }

    /// What the hub last answered for the page.
    pub(in crate::ui) fn page(&self) -> &Page {
        self.held.page()
    }

    /// The mode was entered: a view that ended is made again at the next need, and a cause is said again.
    pub(in crate::ui) fn entered(&mut self) {
        self.held.again();
        self.said = None;
    }

    /// The view ended or could not be made. Where the hub has given no page meanwhile, that stays the cause.
    pub(in crate::ui) fn gone(&mut self, words: String) {
        self.held.gone(words);
    }

    /// Whether the right side is the overview's, on a row that asks for it: it comes up only while the focus is in neither pane
    /// it would cover, so never over a pane that has the keys. The agent pane it covers is never the overview's, and the
    /// preview is where the overview was already up when the focus came there.
    pub(in crate::ui) fn is_up(&self, focus: PaneFocus, covers_agent: bool) -> bool {
        match focus {
            PaneFocus::Preview => self.up,
            PaneFocus::Llm => !covers_agent,
            PaneFocus::NavTree | PaneFocus::Repl => true,
        }
    }

    /// What the right side is `now`, which a focus that then goes to the preview keeps. The Queue over it changes nothing of
    /// what it goes back to.
    pub(in crate::ui) fn looked(&mut self, now: bool) {
        if self.queue.is_none() {
            self.up = now;
        }
    }

    /// The Queue's key: closed, it opens on `session`'s questions, or on every session's where none is shown; open on one
    /// session's, it goes on to every session's; and open on those it stays, for the caller to close: false.
    pub(in crate::ui) fn queue_step(&mut self, session: Option<String>, pane: PaneFocus) -> bool {
        match &mut self.queue {
            None => self.queue = Some(Queue { session, pane }),
            Some(queue) => return queue.session.take().is_some(),
        }
        true
    }

    /// The Queue is open.
    pub(in crate::ui) fn queue_open(&self) -> bool {
        self.queue.is_some()
    }

    /// The pane that had the keys before the open Queue.
    pub(in crate::ui) fn queue_pane(&self) -> Option<PaneFocus> {
        self.queue.as_ref().map(|queue| queue.pane)
    }

    /// The keys moved beneath the open Queue, with a switch of session: `pane` is the one that gets them back.
    pub(in crate::ui) fn queue_gives_back_to(&mut self, pane: PaneFocus) {
        if let Some(queue) = &mut self.queue {
            queue.pane = pane;
        }
    }

    /// The Queue is closed: the pane to give the keys back to, where it was open.
    pub(in crate::ui) fn queue_close(&mut self) -> Option<PaneFocus> {
        self.queue.take().map(|queue| queue.pane)
    }

    /// The open Queue's fragment: `queue`, or `queue=<session>` for one session's.
    pub(in crate::ui) fn queue_fragment(&self, keys: bool) -> Option<String> {
        let session = self.queue.as_ref()?.session.as_deref().map(|id| format!("={}", escape(id))).unwrap_or_default();
        Some(format!("{QUEUE}{session}{}", if keys { KEYS } else { "" }))
    }

    /// The Queue is open, or the page was last told it: the address then waits for no cursor.
    pub(in crate::ui) fn queue_told(&self) -> bool {
        self.queue_open() || self.held.fragment().starts_with(QUEUE)
    }

    /// The overview's keys are `now`: true when they have just left it.
    pub(in crate::ui) fn keys_left(&mut self, now: bool) -> bool {
        std::mem::replace(&mut self.keys, now) && !now
    }

    /// The words to say for `cause`, once: none while it is the one last said since the mode was entered.
    pub(in crate::ui) fn say_once(&mut self, cause: String) -> Option<String> {
        if self.said.as_ref() == Some(&cause) {
            return None;
        }
        Some(self.said.insert(cause).clone())
    }

    /// An overview can show: why none did, as last said since the mode was entered, is no longer true, and is said again if it
    /// comes back.
    pub(in crate::ui) fn unsaid(&mut self) -> Option<String> {
        self.said.take()
    }

    /// The overview is wanted with the fragment `now`, the cursor's row and the keys' place as they are (`ReleasePage::wanted`).
    #[must_use]
    pub(in crate::ui) fn wanted(&mut self, now: &str, bindings: impl FnOnce() -> String) -> Option<Effect> {
        self.held.wanted(now, bindings)
    }

    /// The cursor has settled, or the keys have moved, while the overview shows: the view is given the new fragment, once.
    #[must_use]
    pub(in crate::ui) fn settled(&mut self, now: &str) -> Option<Effect> {
        self.held.settled(now)
    }

    /// The keys are the overview's or not, with no row to give (the cursor settles, or the overview is hidden): the row last given
    /// is said again with the keys' place as it is, once, so the address never says `keys` while the page has them not.
    #[must_use]
    pub(in crate::ui) fn keys_are(&mut self, keys: bool) -> Option<Effect> {
        let row = self.held.fragment().strip_suffix(KEYS).unwrap_or(self.held.fragment()).to_string();
        self.settled(&if keys { row + KEYS } else { row })
    }
}

/// What ends the fragment while the overview has the keys; an id's own `&` is escaped, so nothing else ends so.
pub(in crate::ui) const KEYS: &str = "&keys";

/// The Queue's head; no row's fragment begins so.
const QUEUE: &str = "queue";

/// The fragment for the cursor's row (`None` where the tree has none): `projects` for the root, `others` for `Others`,
/// `sandbox` for the Sandbox, a computer's row under it and a session, and `project=<id>/<id>/...` for a node's row, a group's
/// row of it, a goal, a task, an ended chat or a place in one or a row beneath a place, the path running from the top-level node, or from the node listed under `Others`, down to the node
/// (each id's bytes outside `A-Z a-z 0-9 - . _ ~` written as `%XX`), ending `&open` when the node's row is open or the cursor
/// is on a row inside it. On a goal's row `&goal=<id>` follows, on a task's `&task=<id>`, the id written as the path's are, so
/// it ends no flag and starts none. `&keys` ends the fragment while the overview has the keys.
pub(in crate::ui) fn fragment(row: Option<&TreeRow>, keys: bool) -> String {
    let mut fragment = match row.map(|r| (r.node.kind.as_str(), r)) {
        Some(("projects_others", _)) => "others".to_string(),
        Some(("projects_sandbox" | "projects_computer" | "session", _)) => "sandbox".to_string(),
        Some((kind, row)) if is_of_project(&row.node) => {
            let payload = &row.node.payload;
            let path: Vec<String> = payload
                .get("path")
                .and_then(|p| p.as_array())
                .map(|ids| ids.iter().filter_map(|id| id.as_str()).map(escape).collect())
                .unwrap_or_default();
            let open = if kind == "project" { row.expanded } else { true };
            let one: String = ["goal", "task"].iter().filter_map(|flag| Some(format!("&{flag}={}", escape(payload.get(*flag)?.as_str()?)))).collect();
            format!("project={}{}{one}", path.join("/"), if open { "&open" } else { "" })
        }
        _ => "projects".to_string(),
    };
    if keys {
        fragment.push_str(KEYS);
    }
    fragment
}

/// The rectangle the overview fills, and whether it covers the agent pane: the preview's content rectangle, the agent pane's and
/// the divider between them when the two columns are adjacent with the same top and bottom, else the preview's alone.
pub(in crate::ui) fn overview_rect(preview: Rect, llm: Rect) -> (Rect, bool) {
    let beside = |left: Rect, right: Rect| left.width > 0 && right.width > 0 && left.x + left.width + 1 == right.x;
    let adjacent = preview.y == llm.y && preview.height == llm.height && (beside(preview, llm) || beside(llm, preview));
    if !adjacent {
        return (preview, false);
    }
    let x = preview.x.min(llm.x);
    (Rect { x, width: preview.width + llm.width + 1, ..preview }, true)
}

/// The rectangle the Queue fills, of the two panes as they are with no drawer, and whether no agent pane is drawn beside it: it
/// covers that pane, or the layout has it nowhere (another pane is maximized).
pub(in crate::ui) fn queue_rect(preview: Rect, llm: Rect) -> (Rect, bool) {
    let (rect, covers_agent) = overview_rect(preview, llm);
    (rect, covers_agent || llm.width == 0)
}

#[cfg(test)]
#[path = "overview_tests.rs"]
mod tests;
