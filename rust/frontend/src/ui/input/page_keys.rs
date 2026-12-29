//! The keys of the Projects page and its Queue. They are the page's: it takes them while it has the keyboard, by the scopes its title
//! names, and the window runs none of them. The window tells the page what they are, in its address, and leaves to it the chords among them
//! that are the window's elsewhere.

use super::{is_letter, us_shifted, Action, Chord, ChordKey, KeyBindings, Scope, ACTIONS};
use crate::ui::input::help::Context;
use std::collections::BTreeMap;

/// The window's actions whose keys the page is told beside its own: the first it names in its words, the others it does itself.
const TOLD: [Action; 4] = [Action::QueueToggle, Action::ProjectsChat, Action::WorkspaceCycleNext, Action::WorkspaceCyclePrev];

/// The page has `key` for good, in every scope or in all but the decision page's: no action of `scope` can be bound to it.
pub(super) fn is_fixed(scope: Scope, key: &str) -> bool {
    matches!(key, "Enter" | "Escape" | "Tab" | "Shift+Tab" | "Backspace")
        || scope != Scope::QueuePage && matches!(key, "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Home" | "End")
}

impl Scope {
    /// The name the page's title gives the scope while it holds; `None` for a scope of the window's.
    pub fn in_title(self) -> Option<&'static str> {
        match self {
            Scope::Overview => Some("overview"),
            Scope::Queue => Some("queue"),
            Scope::QueuePage => Some("queue.page"),
            _ => None,
        }
    }
}

impl Action {
    /// A way out of the page: its key is the window's whatever scopes hold.
    fn is_way_out(self) -> bool {
        matches!(self, Action::QueueToggle | Action::ProjectsToggle | Action::ToggleHelp | Action::ToggleHelpDrawer | Action::Quit)
    }
}

impl Chord {
    /// The chord as the page reads a press: the held modifiers, then the key. A letter is small and names its Shift; any other character is
    /// the one the press types on the US layout, so its Shift is not named (`Ctrl+Shift+/` is `Ctrl+?`).
    pub(super) fn in_page(&self) -> String {
        let (key, shift) = match &self.key {
            ChordKey::Named(named) => (format!("{named:?}"), self.shift),
            ChordKey::Char(c) if is_letter(c) => (c.to_lowercase(), self.shift),
            ChordKey::Char(c) => (us_shifted(c).filter(|_| self.shift).unwrap_or(c).to_string(), false),
        };
        let held = [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (shift, "Shift+"), (self.super_, "Super+")];
        held.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect::<String>() + &key
    }
}

impl KeyBindings {
    /// The chords `action` wins in the page while `scope` holds, where the window would run what is `allowed`. The window runs only a chord the
    /// web view can take from the page (`Chord::to_view`). Of those, a chord a way out holds is the window's; any other is the page's first
    /// action to have it, else the window's, else of one of `TOLD` that the page does itself. The Queue's scope holds wherever its decision
    /// page's does. The overview's and the Queue's do not weigh on each other: a key of both is the one's that the keyboard is in.
    fn page_chords(&self, action: Action, scope: Scope, allowed: impl Fn(Action) -> bool) -> Vec<&Chord> {
        let holds = |s: Scope| s == scope || (scope, s) == (Scope::QueuePage, Scope::Queue);
        let wins = |chord: &&Chord| {
            let key = chord.in_page();
            let have = || ACTIONS.iter().filter(|s| self.chords[&s.action].iter().any(|c| c.in_page() == key));
            let runs = |a: Action| chord.to_view().is_some() && allowed(a);
            let page = have().find(|s| holds(s.scope)).filter(|_| !have().any(|s| s.action.is_way_out() && runs(s.action)));
            let does = |a: Action| TOLD.contains(&a) && !a.is_way_out();
            page.or(have().find(|s| runs(s.action))).or(have().find(|s| does(s.action))).is_some_and(|s| s.action == action)
        };
        self.chords[&action].iter().filter(wins).collect()
    }

    /// `page_chords` where the page has the keyboard, with a layer to undo or not.
    fn told_chords(&self, action: Action) -> Vec<&Chord> {
        let page = Context::overview_chords();
        let scope = Some(action.spec().scope).filter(|s| s.in_title().is_some()).unwrap_or(Scope::Overview);
        self.page_chords(action, scope, |a| page.allows(a))
    }

    /// The keys the page is told: a JSON object with a member for each of its actions and of `TOLD`, by the action's name, its value the keys
    /// it wins. No key of the page's own is among them. A plain Space of `queue.toggle`'s is told too, last, though the web view cannot take it:
    /// the page then presses no button with it, where it would send the answer the keys rest on.
    pub(in crate::ui) fn page_bindings(&self) -> String {
        let told = ACTIONS.iter().filter(|s| s.scope.in_title().is_some() || TOLD.contains(&s.action));
        let space = |s: &super::ActionSpec| self.chords[&s.action].iter().map(Chord::in_page).find(|key| s.action == Action::QueueToggle && key == "Space");
        let keys = |s: &super::ActionSpec| self.told_chords(s.action).iter().map(|c| c.in_page()).filter(|key| !is_fixed(s.scope, key)).chain(space(s)).collect::<Vec<_>>();
        serde_json::json!(told.map(|s| (s.name, keys(s))).collect::<BTreeMap<_, _>>()).to_string()
    }

    /// What the page's title leaves to it: by each scope's name the chords of the scope's actions, and by an arrow's the arrow with Ctrl, which
    /// is what the page of a hub older than the window names. Escape is the page's too where the Queue of its key has a decision page open, which
    /// it shuts there: that title names the Queue's scopes and no overview's, and has an entry of its own.
    pub(in crate::ui) fn page_by_title(&self) -> sot_webview::ByTitle {
        use sot_webview::Arrow;
        let scope = |scope: Scope| {
            let chords = ACTIONS.iter().filter(|s| s.scope == scope).flat_map(|s| self.told_chords(s.action)).filter_map(Chord::to_view);
            (scope.in_title().unwrap_or_default().to_string(), chords.collect::<Vec<_>>())
        };
        let arrow = |(name, arrow): (&str, Arrow)| {
            (name.to_string(), vec![sot_webview::Chord { ctrl: true, alt: false, shift: false, super_: false, key: sot_webview::ChordKey::Arrow(arrow) }])
        };
        let arrows = [("up", Arrow::Up), ("down", Arrow::Down), ("left", Arrow::Left), ("right", Arrow::Right)];
        let [overview, queue, page] = [Scope::Overview, Scope::Queue, Scope::QueuePage].map(scope);
        let escape = sot_webview::Chord { ctrl: false, alt: false, shift: false, super_: false, key: sot_webview::ChordKey::Escape };
        let alone = (format!("{} {}", queue.0, page.0), [&queue.1[..], &page.1, &[escape]].concat());
        [overview, queue, page, alone].into_iter().chain(arrows.into_iter().map(arrow)).collect()
    }

    /// The keys the Widgets page is told, spelled as [`page_bindings`](Self::page_bindings) spells them: those of the drawer's own actions
    /// and of its scroll. A chord that is the window's too never reaches the page.
    pub(in crate::ui) fn widget_bindings(&self) -> String {
        let told = ACTIONS.iter().filter(|s| s.scope == Scope::Widgets || matches!(s.action, Action::ScrollPageDown | Action::ScrollPageUp));
        let keys = |s: &super::ActionSpec| self.chords[&s.action].iter().map(Chord::in_page).collect::<Vec<_>>();
        serde_json::json!(told.map(|s| (s.name, keys(s))).collect::<BTreeMap<_, _>>()).to_string()
    }

    /// What the Widgets page's title leaves to it: named `back`, while a widget is shown large or its page has the keys, the keys that
    /// would leave the drawer, which then only come back to the tiles.
    pub(in crate::ui) fn widgets_by_title(&self) -> sot_webview::ByTitle {
        let back = [Action::ReturnNav, Action::RestoreLayout].iter().flat_map(|a| self.view_chords(*a)).collect();
        vec![("back".to_string(), back)]
    }

    /// The keys Help shows for `action` over the page while `scope` holds, as `active_labels` does over a pane.
    pub(in crate::ui) fn page_labels(&self, action: Action, scope: Scope, allowed: impl Fn(Action) -> bool) -> Vec<String> {
        self.page_chords(action, scope, allowed).iter().map(|c| c.label(cfg!(target_os = "macos"))).collect()
    }
}

#[cfg(test)]
#[path = "page_keys_tests.rs"]
mod tests;
