//! A page of the hub's own release in a view of the window, as the window knows it: what the hub answered for the page, the address the
//! view holds and the fragment last given. It returns what to do and touches no view. The overview is one (`overview.rs`), the Widgets
//! drawer the other (`drawer/widgets/page.rs`).

/// What the window does with the page's view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Effect {
    /// Make the view, hidden, on this address.
    Build(String),
    /// Send the built view to this address.
    Navigate(String),
}

/// What the hub answered for the page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::ui) enum Page {
    /// Not asked, or asked and not answered: nothing is known, so nothing is said.
    #[default]
    Awaited,
    /// The page's address (no fragment), as the window reaches it.
    Granted(String),
    /// The hub's daemon is older than the page.
    Older,
    /// The hub gave none, or the window cannot reach it, in plain words.
    Refused(String),
    /// The view on this address ended or could not be made, in the engine's words: until it is tried again or the hub answers again.
    Ended(String, String),
}

#[derive(Default)]
pub(in crate::ui) struct ReleasePage {
    /// What the hub last answered for the page.
    page: Page,
    /// The page's address (no fragment) the view holds, `None` while no view stands. A view stands until it ends or the window ends
    /// it, shown or not: the page may hold words the person has not sent.
    loaded: Option<String>,
    /// The keys the page of that view is told, escaped: those of the moment the view was made, as the view's chords are.
    bindings: String,
    /// The fragment last given the view, without the leading `#`.
    fragment: String,
}

impl ReleasePage {
    /// The hub is asked for its page again: a page it granted stays the page until it answers, and anything else it said is no
    /// longer known to be true.
    pub(in crate::ui) fn asked(&mut self) {
        if !matches!(self.page, Page::Granted(_)) {
            self.page = Page::Awaited;
        }
    }

    /// The hub's answer. The address the view holds already changes nothing; another one (the hub's daemon was started again,
    /// which ended the last) sends the view that holds a page there at once, shown or hidden, with the fragment last given.
    #[must_use]
    pub(in crate::ui) fn told(&mut self, page: Page) -> Option<Effect> {
        self.page = page;
        let Page::Granted(base) = &self.page else { return None };
        if self.loaded.as_ref()? == base {
            return None;
        }
        self.loaded = Some(base.clone());
        Some(Effect::Navigate(address(base, &self.bindings, &self.fragment)))
    }

    /// What the hub last answered for the page.
    pub(in crate::ui) fn page(&self) -> &Page {
        &self.page
    }

    /// The fragment last given the view.
    pub(in crate::ui) fn fragment(&self) -> &str {
        &self.fragment
    }

    /// A view that ended is made again at the next need.
    pub(in crate::ui) fn again(&mut self) {
        if let Page::Ended(base, _) = &mut self.page {
            self.page = Page::Granted(std::mem::take(base));
        }
    }

    /// The view ended or could not be made. Where the hub has given no page meanwhile, that stays the cause.
    pub(in crate::ui) fn gone(&mut self, words: String) {
        self.loaded = None;
        if let Page::Granted(base) = &mut self.page {
            self.page = Page::Ended(std::mem::take(base), words);
        }
    }

    /// The page is wanted with the fragment `now`: the first need makes the view on the page's address, its page told the keys
    /// `bindings` (`KeyBindings::page_bindings`, `widget_bindings`). Nothing where a view stands, or where the hub granted no page.
    #[must_use]
    pub(in crate::ui) fn wanted(&mut self, now: &str, bindings: impl FnOnce() -> String) -> Option<Effect> {
        let Page::Granted(base) = &self.page else { return None };
        if self.loaded.is_some() {
            return None;
        }
        (self.loaded, self.bindings, self.fragment) = (Some(base.clone()), escape(&bindings()), now.to_string());
        Some(Effect::Build(address(base, &self.bindings, now)))
    }

    /// The page is wanted no more, and the window ends the view: true where one stood. The next need makes another.
    #[must_use]
    pub(in crate::ui) fn ended(&mut self) -> bool {
        self.loaded.take().is_some()
    }

    /// The view is given the fragment `now`, once.
    #[must_use]
    pub(in crate::ui) fn settled(&mut self, now: &str) -> Option<Effect> {
        let base = self.loaded.as_deref().filter(|_| self.fragment != now)?;
        let to = address(base, &self.bindings, now);
        self.fragment = now.to_string();
        Some(Effect::Navigate(to))
    }
}

/// The page's address for the view: the page's, with one more member of its query for the keys, and the window's fragment.
fn address(base: &str, bindings: &str, fragment: &str) -> String {
    format!("{base}{}bindings={bindings}#{fragment}", if base.contains('?') { '&' } else { '?' })
}

/// The bytes of an id, or of the keys, outside the unreserved characters, as `%XX` of its UTF-8.
pub(in crate::ui) fn escape(id: &str) -> String {
    id.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}
