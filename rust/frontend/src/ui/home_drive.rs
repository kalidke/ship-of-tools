//! The home base's glue to the window: the ask for its grant at the hub's hello and the grant's reply. The owner is
//! `home.rs`.

use crate::ui::home::{page_to_ask, Effect, Event};
use crate::ui::*;

impl State {
    /// The hub's hello: ask it for the home page's grant (the same URL again changes nothing). The page is on the
    /// hub, and it is the one page that may have the shared right.
    pub(in crate::ui) fn ask_home_grant(&mut self, hello_host: &HostKey) {
        let hub = self.monitor_host();
        let Some(path) = page_to_ask(hello_host, &hub, self.settings.home_page.as_deref()).map(str::to_string) else {
            return;
        };
        let request = OutgoingReq::DocsOpen {
            path,
            direct: sot_protocol::ReplyScope::None,
            shared: true,
            slot: sot_protocol::PageSlot::HomeBase,
        };
        if let Err(e) = self.send_to(hello_host, request) {
            tracing::warn!(error = %e, "failed to dispatch the home page's docs.open");
        }
    }

    /// The hub's answer for the home page's slot.
    pub(in crate::ui) fn on_home_opened(&mut self, event_host: HostKey, result: Result<String, String>) {
        let result = match result {
            Ok(url) => self
                .ensure_proxy_for_url(&event_host, &url, crate::ui::page_proxy::PageSource::Served)
                .ok_or_else(|| "home page \u{b7} the page proxy to the hub is not open".to_string()),
            Err(words) => {
                let hub = host_label(&self.hosts.declared_host, &event_host);
                Err(format!("home page \u{b7} {hub} did not grant it: {words}"))
            }
        };
        for effect in self.home.on(Event::Granted(result)) {
            // The view and the key that use the other effects come with later changes.
            if let Effect::Say(words) = effect {
                self.status.set(words);
            }
        }
    }
}
