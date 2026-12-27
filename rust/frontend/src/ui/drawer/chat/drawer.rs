//! The chat drawer's model: the owner, the row it follows and the reads in flight. State sends what its methods return.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use sot_protocol::chat::{Ts, MAX_NAME};
use sot_protocol::chat::slack_app_name;
use sot_protocol::ops::{ChatChannel, ChatCode, ChatFileVariant, ChatHistoryReq, ChatPairRes, ChatPostFileReq, ChatPostFileRes, ChatPostKind, ChatPostReq, ChatPostRes, ChatResolveRes, ChatService, ChatTarget, ChatUnconfigured, ChatUnlinked, ChatWorkspaceInfo};

use crate::net::dial::HostKey;
use crate::net::transport::{ChatEvt, ChatReply, OutgoingReq};
use crate::ui::ResultRowIdentity;
use crate::ui::render::quad::ScreenRect;

use super::compose::{Compose, ComposeText, Edit};
use super::connect::{Asks, Connect};
use super::owner::{dead, ChatOwner, Fill, Out, PostReply, PostShown, Posting};
use super::picker::{invite, pair_words, Body, Pick, Picker};
use super::pictures::ChatPictures;
use super::row_channel::{computer, RowChannel, Stand};
use super::thread::Thread;
use super::view::{ChatHit, ChatView, News, Step};
use crate::ui::input::keybindings::Action;
use crate::ui::motion::ScrollMotion;

/// A `chat.history` request in flight. `orphan`: its reader gave it up, so its reply is dropped.
struct Read {
    req: ChatHistoryReq,
    orphan: bool,
}

/// Every read in flight, per host, so two equal reads are never in flight together (replies are matched by value and
/// may come back in either order). A read equal to one in flight waits in `held`.
#[derive(Default)]
struct Flight {
    reads: HashMap<HostKey, Vec<Read>>,
    held: Vec<Out>,
}

impl Flight {
    /// What may go out now; a read equal to one in flight is held, and a read that goes is in flight.
    fn send(&mut self, outs: Vec<Out>) -> Vec<Out> {
        let mut go = Vec::new();
        for out in outs {
            let (host, OutgoingReq::ChatHistory { req }) = &out else { go.push(out); continue };
            let reads = self.reads.entry(host.clone()).or_default();
            if reads.iter().any(|r| &r.req == req) {
                self.held.push(out);
            } else {
                reads.push(Read { req: req.clone(), orphan: false });
                go.push(out);
            }
        }
        go
    }

    /// A reply came: its one equal entry leaves; whether that entry was an orphan, and so the reply is dropped.
    fn answered(&mut self, host: &HostKey, req: &ChatHistoryReq) -> bool {
        let Some(reads) = self.reads.get_mut(host) else { return false };
        reads.iter().position(|r| &r.req == req).is_some_and(|i| reads.remove(i).orphan)
    }

    /// A reader gave the read up: a read still held is cancelled, one in flight stays as an orphan.
    fn abandon(&mut self, host: &HostKey, req: &ChatHistoryReq) {
        let held = |o: &Out| matches!(o, (h, OutgoingReq::ChatHistory { req: r }) if h == host && r == req);
        if let Some(i) = self.held.iter().position(held) {
            self.held.remove(i);
        } else if let Some(r) = self.reads.get_mut(host).and_then(|v| v.iter_mut().find(|r| &r.req == req)) {
            r.orphan = true;
        }
    }

    /// A link changed: nothing of that host is in flight, and no reply will come. Another host's reads stay. A read of
    /// that host still held is cancelled by `owner_outs` and, for the thread, `give_up_read` (a link change is a give-up).
    fn clear(&mut self, host: &HostKey) {
        self.reads.remove(host);
    }
}

#[derive(Default)]
pub(in crate::ui) struct ChatDrawer {
    owner: ChatOwner,
    /// The thumbnails of the image files the view places.
    pictures: ChatPictures,
    rows: RowChannel,
    flight: Flight,
    view: ChatView,
    /// The open thread, which holds the channel's view meanwhile: the one switch for which collection the drawer shows.
    thread: Option<Thread>,
    compose: Compose,
    /// How many compose rows the last frame drew at the drawer's foot: the records' body is that much shorter.
    foot: u16,
    /// Why reading the shown channel or its threads in Slack does not clear its count, for the foot (`PostCounts::why_kept`).
    kept: Option<&'static str>,
    /// The tile a left press landed on, and where: its release there opens the picture.
    tile_pressed: Option<((f32, f32), super::view::Tile)>,
    /// The words of the last post's or picture's outcome, until the status line takes them.
    notice: Option<String>,
    /// The name being typed at the drawer's foot, while Enter found none set: the keys edit it, not the draft.
    asking: Option<String>,
    /// The one modal screen (the Connect step or the channel picker), which holds the channel's view meanwhile, and the row
    /// whose picker Escape closed: the picker opens by itself for an unmapped row, once, until the row changes.
    modal: Option<Modal>,
    dismissed: Option<ResultRowIdentity>,
    /// The one `chat.connect` in flight, whatever has become of the step that sent it: no step sends another until its
    /// reply, so a reply is only ever the connecting step's.
    connect_sent: Option<HostKey>,
    /// The login the person's app is named for (`connect::login`, set by State).
    login: &'static str,
    /// How far the last frame's modal body could scroll, and the rows it had: the scroll's bound and its page.
    body_end: (u16, u16),
    /// The one `chat.pair` in flight, whatever has become of the picker that sent it: nothing is sent until its reply.
    pair_sent: Option<ResultRowIdentity>,
    /// The drawer has the keys (State sets it each frame): only then does an unmapped row open the picker by itself.
    focused: bool,
    /// What each connected host's hello said of whether its daemon posts a person's chat post under their own Slack token; a host
    /// is here only while its link is up and its hello was read, so the hint says nothing of a daemon it has not heard from.
    posts_as_person: std::collections::HashMap<HostKey, bool>,
    /// A post from this drawer has been proved made, here or in an earlier window on this computer (`set_posted_before`): the
    /// foot's explanation is shown only while none has. `first_post` holds the proof from this run until State has kept it.
    posted_before: bool,
    first_post: bool,
    /// The last `chat.workspaces` answer of each host whose link is up, whatever asked it: the one source of the name a
    /// line inviting a workspace's Slack app gives it (`app_name`). `asked`: the hosts asked on the drawer's own behalf
    /// (a channel its Slack app cannot read), once per link.
    workspaces: HashMap<HostKey, Vec<ChatWorkspaceInfo>>,
    asked: std::collections::HashSet<HostKey>,
}

/// What holds the drawer's body in place of the records, one at a time. Whatever it is, the drawer parks the channel's view
/// behind it, scrolls its body, routes the keys to it first, and ends it at a row change, a hidden drawer and a link change
/// of its host.
struct Modal {
    kind: Kind,
    parked: ChatView,
    /// The body's rows scrolled past, and the eased motion toward what PageUp and PageDown asked.
    scroll: u16,
    motion: ScrollMotion,
}

enum Kind {
    Connect(Connect),
    Picker(Picker),
}

impl Modal {
    fn host(&self) -> &HostKey {
        match &self.kind {
            Kind::Connect(c) => c.host(),
            Kind::Picker(p) => &p.row.host,
        }
    }
}

/// The records the channel's view shows: the watch's, or, for a row that has come back and whose resolve is not answered, those
/// the owner parked for the channel its last answer named. The second are only drawn; the owner has no watch for them.
fn held_records<'a>(owner: &'a ChatOwner, rows: &RowChannel) -> Vec<(&'a sot_protocol::chat::ChatRecord, bool)> {
    match rows.unconfirmed() {
        Some(u) => owner.parked_records(u.host, u.workspace, u.channel.as_str()),
        None => owner.records(),
    }
}

/// How far a release may be from its press, in pixels each way, and still be a click on a tile.
const CLICK_SLOP_PX: f32 = 4.0;

/// What a request that could not be queued is told, as if the hub had refused it `unavailable`: a post, a pair, a channel
/// list or a picture never written is not left waiting for a reply that cannot come (`State::with_chat` feeds it to `on_evt`).
pub(super) fn never_written(req: &OutgoingReq) -> Option<ChatEvt> {
    let refused = ChatCode::Unavailable;
    Some(match req {
        OutgoingReq::ChatPost { req } => ChatEvt::Posted { req: req.clone(), reply: ChatReply::Done(ChatPostRes::Refused { code: refused }) },
        OutgoingReq::ChatPostFile { req } => ChatEvt::FilePosted { req: req.clone(), reply: ChatReply::Done(ChatPostFileRes::Refused { code: refused }) },
        OutgoingReq::ChatPair { row, channel, .. } => ChatEvt::Paired { row: row.clone(), channel: channel.clone(), reply: ChatReply::Refused(refused) },
        OutgoingReq::ChatChannels { workspace } => ChatEvt::Channels { workspace: workspace.clone(), reply: ChatReply::Refused(refused) },
        OutgoingReq::ChatWorkspaces => ChatEvt::Workspaces { reply: ChatReply::Refused(refused) },
        OutgoingReq::ChatConnect { .. } => ChatEvt::Connect { reply: ChatReply::Refused(refused) },
        OutgoingReq::ChatFile { req } => ChatEvt::File { req: req.clone(), reply: ChatReply::Refused(refused) },
        _ => return None,
    })
}

/// What the status line says of a post's outcome, by whether it was a file post (`file`); a post made says nothing here
/// (its draft is gone, and a file's share is said by `settle`) unless a name in it was left as text.
pub(super) fn post_words(shown: &PostShown, file: bool, host: &str) -> Option<String> {
    Some(match shown {
        PostShown::Posted(mentioned, unlinked) if file || (mentioned.is_empty() && unlinked.is_empty()) => return None,
        PostShown::Posted(mentioned, unlinked) => format!("posted{}", told(mentioned, unlinked)),
        // A file post sends no name: the daemon refuses a file whose name Slack cannot take.
        PostShown::Refused(ChatCode::BadRequest) if file => "not posted: the file's name is not one the chat can send".into(),
        PostShown::Refused(ChatCode::BadRequest) => "not posted: the chat name is not valid; fix the name = line under [chat] in settings.toml (the settings file this window loaded)".into(),
        PostShown::Refused(code) => format!("not posted: {}", code.text()),
        PostShown::Limited(secs, assumed) => wait_words(*secs, *assumed),
        PostShown::Unknown => "may have been posted: check the channel before sending it again".into(),
        PostShown::Outdated => format!("not posted: update Ship of Tools on {}, then post again", computer(host)),
    })
}

/// What a post's reply told of its `@` names, as the status line ends its words with it: wire's one form
/// (`told_words`), shared with `sot-fe chat post`.
pub(super) fn told(mentioned: &[String], unlinked: &[ChatUnlinked]) -> String {
    sot_protocol::ops::told_words(mentioned, unlinked)
}

/// What the preview shows when `chat.post_file` asks for its file.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) enum Previewed<'a> {
    /// A file of the row's project: its node.
    File(&'a str),
    /// A picture opened from the chat, which shows with no node since it is no file of the project; `key` is the post key's
    /// label, as its binding names it.
    ChatPicture { key: &'a str },
    /// Nothing.
    Nothing,
}

/// The status line's words for `chat.post_file` with nothing in the preview, or only the window's start-up picture.
pub(super) const NO_FILE_WORDS: &str = "not posted: the preview shows no file";

/// The status line's words for a connect refused `other_app` after its step was closed.
pub(super) fn not_replaced_words() -> String {
    let p = super::connect::PRIMARY;
    format!("Slack not connected: those codes may belong to a different Slack app than the one connected now, and nothing changed. To decide, open the channel list ({p}+Shift+k), choose Connect a Slack workspace and paste the three codes again")
}

/// The status line's words for a connect refused `mixed_apps` after its step was closed: the wire's, then where to paste.
pub(super) fn mixed_words() -> String {
    let p = super::connect::PRIMARY;
    format!("Slack not connected: {}. Open the channel list ({p}+Shift+k), choose Connect a Slack workspace and paste the three codes of one Slack app", ChatCode::MixedApps.text())
}

/// The status line's words for `chat.post_file` over a picture opened from the chat: what the preview shows, why it is not
/// posted, and what to do.
pub(super) fn chat_picture_words(key: &str) -> String {
    format!("not posted: the preview shows a picture opened from the chat, which is not a file of this project; show a file in the preview, then press {key}")
}

/// The status line's words for a rate limit: the seconds left, with `about` when the wait is a guess.
pub(super) fn wait_words(secs: u64, assumed: bool) -> String {
    format!("not posted: Slack asked for a pause; wait {}{secs} s", if assumed { "about " } else { "" })
}

impl ChatDrawer {
    /// The frame: follow the wanted row (see `RowChannel`) and pace the owner. The flag asks for another frame.
    pub(super) fn tick(&mut self, wanted: Option<ResultRowIdentity>, now: Instant) -> (Vec<Out>, bool) {
        let step = self.rows.tick(wanted, now);
        let mut outs = Vec::new();
        // The prompt belongs to the draft being posted and ends where its thread ends: a changed row, a hidden drawer and an
        // unmapped row all leave the row unmapped for the frame, so a message typed later is never typed into the name.
        if self.rows.stand() != Stand::Mapped {
            self.cancel_name();
        }
        if step.changed {
            // Another row's records are not the reader's place, and its thread and its modal screen are no one's.
            self.close_thread();
            self.close_modal();
            self.dismissed = None;
            self.view.reset();
            self.pictures.cancel_open();
            outs = self.owner_outs(ChatOwner::stop);
        }
        outs.extend(step.resolve);
        outs.extend(self.follow_setup());
        // An unmapped row opens the picker by itself while the drawer has the keys, once per row (Escape keeps it closed).
        if self.focused && self.modal.is_none() && self.rows.stand() == Stand::Unmapped && self.dismissed.as_ref() != self.rows.row() {
            let row = self.rows.row().cloned();
            outs.extend(self.open_picker(row.as_ref()).unwrap_or_default());
        }
        if let Some(Modal { kind: Kind::Connect(c), .. }) = self.modal.as_mut() {
            outs.extend(c.ask_unread(now));
        }
        // A channel its Slack app cannot read names that app in its words: the hub is asked which it is, once per link.
        if let Some(host) = self.rows.row().map(|r| r.host.clone()).filter(|h| self.unreadable() && !self.workspaces.contains_key(h)) {
            if self.asked.insert(host.clone()) {
                outs.push((host, OutgoingReq::ChatWorkspaces));
            }
        }
        outs.extend(self.owner_outs(|o| o.tick(now)));
        outs.extend(self.thread_outs(|t| t.tick(now)));
        outs.extend(self.pictures.asks(now));
        (outs, step.settling)
    }

    /// The name a line inviting `workspace`'s Slack app on `host` gives it: Slack's name for that app's bot, as the hub's
    /// last `chat.workspaces` answer gave it, else the name the setup gives the person's Slack app (`slack_app_name`).
    fn app_name(&self, host: &str, workspace: Option<&str>) -> String {
        let entry = self.workspaces.get(host).and_then(|l| l.iter().find(|w| Some(w.id.as_str()) == workspace && w.running));
        entry.and_then(|w| w.app_name.as_deref()).map_or_else(|| slack_app_name(self.login), |n| crate::ui::chrome::cell_row(n).into_owned())
    }

    /// The Connect step follows the row's stand: `unconfigured` begins it (in place of the picker, but for one the step
    /// itself opened to move the project to another workspace) or tells it the reason again; another answer ends one begun
    /// from `unconfigured` while the person is still pasting (`Connect::ends_on_another_answer`). A step for a row whose
    /// workspace failed asks which workspaces run, so it can offer another's channels.
    fn follow_setup(&mut self) -> Vec<Out> {
        match self.rows.stand() {
            Stand::Unconfigured(reason) => match self.modal.as_mut().map(|m| &mut m.kind) {
                Some(Kind::Connect(c)) => c.reason(reason),
                Some(Kind::Picker(p)) if p.away() => {}
                _ => {
                    if let Some(host) = self.rows.row().map(|r| r.host.clone()) {
                        let failed = self.rows.workspace().map(str::to_string);
                        let ask = failed.is_some().then(|| (host.clone(), OutgoingReq::ChatWorkspaces));
                        self.open_modal(Kind::Connect(Connect::new(host, reason, self.login, true).in_workspace(failed)));
                        return ask.into_iter().collect();
                    }
                }
            },
            Stand::Resolving => {}
            _ => {
                if self.connect().is_some_and(Connect::ends_on_another_answer) {
                    self.close_modal();
                }
            }
        }
        Vec::new()
    }

    /// The modal screen takes the body: the channel's view (or a modal's before it) is set aside, the thread closed and the name
    /// prompt ended.
    fn open_modal(&mut self, kind: Kind) {
        self.close_modal();
        self.close_thread();
        self.cancel_name();
        let parked = self.parked_view();
        self.modal = Some(Modal { kind, parked, scroll: 0, motion: ScrollMotion::default() });
    }

    /// The modal screen ends, dropping what it holds, and the channel's view returns.
    fn close_modal(&mut self) -> Option<Kind> {
        let m = self.modal.take()?;
        self.view = m.parked;
        Some(m.kind)
    }

    fn connect(&self) -> Option<&Connect> {
        match self.modal.as_ref().map(|m| &m.kind) {
            Some(Kind::Connect(c)) => Some(c),
            _ => None,
        }
    }

    fn picker(&self) -> Option<&Picker> {
        match self.modal.as_ref().map(|m| &m.kind) {
            Some(Kind::Picker(p)) => Some(p),
            _ => None,
        }
    }

    fn picker_mut(&mut self) -> Option<&mut Picker> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Picker(p)) => Some(p),
            _ => None,
        }
    }

    /// Whether the Connect step shows: every key in the drawer is then its own (`connect::connect_action`).
    pub(in crate::ui) fn in_setup(&self) -> bool {
        self.connect().is_some()
    }

    /// The tokens the Connect step holds, for a test that a step kept or dropped them.
    #[cfg(test)]
    pub(super) fn setup_held(&self) -> Option<(Option<String>, Option<String>, Option<String>)> {
        self.connect().map(|c| {
            let (bot, user, app) = c.held();
            (bot.map(str::to_string), user.map(str::to_string), app.map(str::to_string))
        })
    }

    /// The login the person's app is named for (State sets `connect::login()`; a test its own).
    pub(in crate::ui) fn set_login(&mut self, login: &'static str) {
        self.login = login;
    }

    /// A key in the Connect step (`Connect::key`). Enter on the connected screen opens the picker once the row has resolved
    /// again; until then it says so.
    pub(super) fn setup_key(&mut self, action: Option<Action>, paste: Option<&str>) -> (Vec<Out>, Asks) {
        let busy = self.connect_sent.is_some();
        let Some(Kind::Connect(c)) = self.modal.as_mut().map(|m| &mut m.kind) else { return (Vec::new(), Asks::default()) };
        let screen = c.title();
        let (out, mut asks) = c.key(action, paste, busy);
        if c.title() != screen {
            self.modal.iter_mut().for_each(|m| (m.scroll, m.motion) = (0, ScrollMotion::default()));
        }
        if let Some((host, _)) = &out {
            self.connect_sent = Some(host.clone());
        }
        let mut outs: Vec<Out> = out.into_iter().collect();
        let connected = self.connect().and_then(Connect::connected).map(str::to_string);
        if asks.away {
            // Ctrl+Shift+k over a workspace whose connection failed: the channels of the others, the step behind.
            self.close_modal();
            let row = self.rows.row().cloned();
            outs.extend(self.open_picker_at(row.as_ref(), None, true).unwrap_or_default());
        } else if asks.done {
            let row = self.rows.row().cloned();
            // A row whose own workspace still failed, and another workspace connected: the project moves there.
            let elsewhere = connected.is_some() && self.rows.workspace().is_some_and(|w| Some(w) != connected.as_deref());
            match self.rows.stand() {
                Stand::Mapped | Stand::Unmapped => {
                    self.close_modal();
                    outs.extend(self.open_picker_at(row.as_ref(), connected, false).unwrap_or_default());
                }
                Stand::Unconfigured(_) if elsewhere => {
                    self.close_modal();
                    outs.extend(self.open_picker_at(row.as_ref(), connected, true).unwrap_or_default());
                }
                Stand::Resolving => {
                    asks.notice = Some("setting up the chat: press Enter again in a few seconds to choose this project's channel".into());
                }
                // Anything else (the workspace connected still fails, the link went): the row's stand shows again.
                _ => drop(self.close_modal()),
            }
        }
        (outs, asks)
    }

    /// A scroll over a modal screen: its body moves a third of its rows for a page, one for a line, eased over `length`.
    fn scroll_modal(&mut self, up: bool, step: Step, now: Instant, length: Duration) {
        let page = match step {
            Step::Page => i32::from((self.body_end.1 / 3).max(1)),
            Step::Line => 1,
        };
        let end = self.body_end.0;
        if let Some(m) = self.modal.as_mut() {
            let rows = m.motion.ask_rows(if up { -page } else { page }, now, length);
            m.scroll = m.scroll.saturating_add_signed(rows as i16).min(end);
        }
    }

    /// What the chrome found the last frame's modal body to hold: how far it scrolls, and its rows.
    pub(in crate::ui) fn set_body_end(&mut self, end: u16, rows: u16) {
        self.body_end = (end, rows);
        if let Some(m) = self.modal.as_mut() {
            m.scroll = m.scroll.min(end);
        }
    }

    /// When the owner's next short-paced watch is due (`ChatOwner::next_ask`), the wanted row is next resolved for its
    /// name (`RowChannel::next_ask`), or a placed picture is next asked for (`ChatPictures::next_ask`), whichever is first:
    /// the instant to wake the window for.
    pub(in crate::ui) fn next_ask(&self) -> Option<Instant> {
        [self.owner.next_ask(), self.rows.next_ask(), self.pictures.next_ask(), self.connect().and_then(Connect::next_ask)].into_iter().flatten().min()
    }

    /// A link coming up, with its hello's word on whether the daemon posts as the person (`posts_as_person`, which the compose
    /// hint reads), or going (the word goes with it).
    pub(super) fn on_connection(&mut self, host: &HostKey, up: bool, posts_as_person: bool, now: Instant) -> Vec<Out> {
        self.rows.on_connection(host, up);
        if up {
            self.posts_as_person.insert(host.clone(), posts_as_person);
        } else {
            self.posts_as_person.remove(host);
        }
        // What the host said of its workspaces is the last link's.
        self.workspaces.remove(host);
        self.asked.remove(host);
        self.cancel_name();
        // A link change of a modal screen's host ends it, and any token it holds.
        if self.modal.as_ref().is_some_and(|m| m.host() == host) {
            self.close_modal();
        }
        self.flight.clear(host);
        if self.pictures.on_connection(host, up, now) {
            self.notice = Some(format!("picture not opened: the connection to {} changed before it arrived", computer(host)));
        }
        let mut outs = self.owner_outs(|o| o.on_connection(host, up, now));
        if self.thread.as_ref().is_some_and(|t| t.host() == host) {
            if up {
                outs.extend(self.restart_thread());
            } else {
                self.give_up_read();
            }
        }
        outs
    }

    pub(super) fn on_bus_lost(&mut self, host: &HostKey, bus: &str, now: Instant) -> Vec<Out> {
        self.owner_outs(|o| o.on_bus_lost(host, bus, now))
    }

    /// Which workspaces run: the picker asks one's channels; the Connect step learns whether another runs, and what the
    /// hub says of the Slack app of the workspace it is about.
    fn on_workspaces(&mut self, host: &HostKey, reply: ChatReply<sot_protocol::ops::ChatWorkspacesRes>) -> Vec<Out> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Picker(p)) if &p.row.host == host => match p.on_workspaces(reply) {
                Some(workspace) => vec![(host.clone(), OutgoingReq::ChatChannels { workspace })],
                None => Vec::new(),
            },
            Some(Kind::Connect(c)) if c.host() == host => {
                c.on_workspaces(&reply);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn on_evt(&mut self, host: &HostKey, evt: ChatEvt, now: Instant) -> Vec<Out> {
        match evt {
            // The wanted row's answer decides its watch: `mapped` watches, anything else (unmapped, invalid, refused, an
            // old daemon) ends it. An answer for a row no longer wanted is nothing.
            ChatEvt::Resolved { row, reply } if self.rows.wants(host, &row) => {
                self.rows.answered(&reply, now);
                match reply {
                    ChatReply::Done(ChatResolveRes::Mapped { workspace, channel, .. }) => {
                        let target = ChatTarget { row, workspace, channel };
                        self.owner_outs(|o| o.watch(host.clone(), target, now))
                    }
                    _ => self.owner_outs(ChatOwner::stop),
                }
            }
            ChatEvt::Resolved { .. } => Vec::new(),
            // Which workspaces run: the picker asks one's channels; the Connect step learns whether another runs.
            ChatEvt::Workspaces { reply } => {
                if let ChatReply::Done(res) = &reply {
                    self.workspaces.insert(host.clone(), res.workspaces.clone());
                }
                self.on_workspaces(host, reply)
            }
            ChatEvt::Channels { workspace, reply } => {
                if let Some(p) = self.picker_mut().filter(|p| &p.row.host == host) {
                    p.on_channels(workspace.as_deref(), reply);
                }
                Vec::new()
            }
            // Any connect reply changes what the hub answers: the row is resolved again at once. Only the connecting step sent
            // it (`connect_sent`), so only that step reads it.
            ChatEvt::Connect { reply } => {
                self.connect_sent = self.connect_sent.take().filter(|h| h != host);
                // A set of two Slack apps' codes was not saved: with its step closed while it connected, the status line
                // says so in the wire's words.
                if matches!(reply, ChatReply::Refused(ChatCode::MixedApps)) && !self.connect().is_some_and(|c| c.host() == host && c.connecting()) {
                    self.notice = Some(mixed_words());
                }
                let mut outs = Vec::new();
                if let Some(Kind::Connect(c)) = self.modal.as_mut().map(|m| &mut m.kind) {
                    if c.host() == host {
                        c.answered(reply);
                        // The connected screen asks at once which channels the Slack app connected cannot read.
                        outs.extend(c.ask_unread(now));
                    }
                }
                self.rows.ask_again(host);
                outs
            }
            // Nothing was saved, so the row is not resolved again: the connecting step asks the person, and with none (closed
            // while it was connecting) the status line says nothing changed.
            ChatEvt::OtherApp(other) => {
                self.connect_sent = self.connect_sent.take().filter(|h| h != host);
                match self.modal.as_mut().map(|m| &mut m.kind) {
                    Some(Kind::Connect(c)) if c.host() == host && c.connecting() => c.asked(other),
                    _ => self.notice = Some(not_replaced_words()),
                }
                Vec::new()
            }
            ChatEvt::ConnectUnknown => {
                self.connect_sent = self.connect_sent.take().filter(|h| h != host);
                if self.connect().is_some_and(|c| c.host() == host && c.connecting()) {
                    self.close_modal();
                }
                self.notice = Some(format!("Slack may be connected: {} did not answer before the connection ended; checking again. If the panel still says Slack is not connected after a minute, connect Slack again", computer(host)));
                self.rows.ask_again(host);
                Vec::new()
            }
            ChatEvt::Paired { row, channel, reply } => {
                self.on_paired(host, &row, channel.as_ref(), Some(&reply));
                Vec::new()
            }
            ChatEvt::PairUnknown { row, channel } => {
                self.on_paired(host, &row, channel.as_ref(), None);
                Vec::new()
            }
            ChatEvt::History { req, reply } => {
                let orphan = self.flight.answered(host, &req);
                let mut outs = match (orphan, req.thread.is_some()) {
                    (true, _) => Vec::new(),
                    (false, true) => self.thread_outs(|t| t.on_reply(host, &req, reply, now)),
                    (false, false) => self.owner_outs(|o| o.on_evt(host, ChatEvt::History { req, reply }, now)),
                };
                let held = std::mem::take(&mut self.flight.held);
                outs.extend(self.flight.send(held));
                outs
            }
            ChatEvt::Posted { req, reply } => self.settle(host, Posting::Text(req), reply.into(), now),
            ChatEvt::FilePosted { req, reply } => self.settle(host, Posting::File(req), reply.into(), now),
            ChatEvt::File { req, reply } if req.variant == ChatFileVariant::Thumb => self.pictures.on_reply(host, &req, reply, now),
            ChatEvt::File { req, reply } => {
                let (outs, words) = self.pictures.on_original(host, &req, reply, now);
                self.notice = words.or(self.notice.take());
                outs
            }
            // A service that is not running, and a watch it refused `unavailable`, may have ended for good (an app token of
            // another app, a token Slack refused): the row is resolved again on the next frame, so an `unconfigured` answer
            // brings the Connect step. The owner reads the event as before.
            evt => {
                if matches!(&evt, ChatEvt::Status(s) if s.service != ChatService::Running)
                    || matches!(&evt, ChatEvt::Watched { reply: ChatReply::Refused(ChatCode::Unavailable), .. })
                {
                    self.rows.check_again(host);
                }
                self.owner_outs(|o| o.on_evt(host, evt, now))
            }
        }
    }

    /// Enter: posts `row`'s draft once, to the channel and thread it was begun in, under `name` (`[chat] name`, `None` when unset or
    /// blank). It needs a draft with something in it, no post waiting and no `limited` wait running; with no name it asks for
    /// one (`asking`) and sends nothing. A daemon that posts as the person (its hello said so) puts no name on the post, so
    /// the window neither asks for one nor sends one (an empty name, as a file's post does). The draft stays until a reply
    /// proves the post.
    pub(in crate::ui) fn send(&mut self, row: Option<&ResultRowIdentity>, name: Option<&str>, now: Instant) -> Result<Vec<Out>, String> {
        let Some(row) = row else { return Err("no project is selected to write to".into()) };
        self.may_post(row)?;
        // Enter over an unmapped row with nothing typed asks for its channel.
        if self.modal.is_none() && self.rows.stand() == Stand::Unmapped && self.compose.draft(row).is_none_or(|d| d.text.is_empty()) {
            return self.open_picker(Some(row));
        }
        if self.owner.posting_row().is_some() {
            return Err("posting…".into());
        }
        let Some(draft) = self.compose.draft(row).filter(|d| !d.text.trim().is_empty()) else { return Err("nothing to post".into()) };
        // A daemon that posts as the person reads no name; any other posts under it. No name set: the foot asks for one, the
        // draft stays, and nothing is sent; the next Enter posts it.
        let as_person = self.posts_as_person.get(&row.host) == Some(&true);
        let Some(name) = name.or(as_person.then_some("")) else {
            // The prompt is for a row whose channel is mapped (`tick` ends it anywhere else): any other stand says its own words.
            let stand = self.rows.stand();
            if stand != Stand::Mapped {
                return Err(format!("not posted: {}", stand.words(self.rows.host())));
            }
            self.ask_name();
            return Ok(Vec::new());
        };
        if let Some((secs, assumed)) = self.owner.waiting(now) {
            return Err(wait_words(secs, assumed));
        }
        let req = ChatPostReq { target: draft.dest.clone(), thread: draft.thread.clone(), kind: ChatPostKind::Person, name: if as_person { String::new() } else { name.to_string() }, text: draft.text.clone() };
        let host = row.host.clone();
        Ok(self.owner_outs(|o| o.post(host, Posting::Text(req)).into_iter().collect()))
    }

    /// Whether a post key may post: not while a screen (the picker, the Connect step) or the name prompt holds the drawer,
    /// which would post what that screen hides. `send` and `send_file` both ask it first, with the row the key acts on: a row
    /// the last frame did not follow is not yet resolved, and a row's channel is the one it had when last shown until its
    /// resolve is answered, so nothing is posted for either.
    fn may_post(&self, row: &ResultRowIdentity) -> Result<(), String> {
        if self.rows.row() != Some(row) {
            return Err("not posted: no channel to write to".into());
        }
        if self.rows.unconfirmed().is_some() {
            return Err("not posted: the project's channel is being read again; try again in a moment".into());
        }
        match (&self.modal, &self.asking) {
            (None, None) => Ok(()),
            _ => Err("not posted: close the screen open in the chat first".into()),
        }
    }

    /// `chat.post_file`: posts the file the preview shows (`previewed`, the installed node of the row the chat shows) once, under the
    /// person's own Slack token, with `row`'s draft as its comment, into the draft's destination, else the watched channel and
    /// the open thread. It takes the one post slot; only a reply that proves the share clears the draft. A preview with no
    /// file (nothing shown, or a picture opened from the chat) posts nothing and says why.
    pub(in crate::ui) fn send_file(&mut self, row: Option<&ResultRowIdentity>, previewed: Previewed<'_>, now: Instant) -> Result<Vec<Out>, String> {
        let Some(row) = row else { return Err("no project is selected to post for".into()) };
        self.may_post(row)?;
        let node = match previewed {
            Previewed::File(node) => node,
            Previewed::ChatPicture { key } => return Err(chat_picture_words(key)),
            Previewed::Nothing => return Err(NO_FILE_WORDS.into()),
        };
        if self.owner.posting_row().is_some() {
            return Err("posting…".into());
        }
        // An older hub posts a person's file as the app or not at all.
        if self.posts_as_person.get(&row.host) == Some(&false) {
            return Err(post_words(&PostShown::Outdated, true, &row.host).unwrap_or_default());
        }
        if let Some((secs, assumed)) = self.owner.waiting(now) {
            return Err(wait_words(secs, assumed));
        }
        let draft = self.compose.draft(row);
        let (target, thread) = match draft.map(|d| (d.dest.clone(), d.thread.clone())) {
            Some(dest) => dest,
            None => match self.watch_for(row) {
                Some(t) => (t.clone(), self.thread.as_ref().map(|t| t.parent_ts().clone())),
                None => return Err("not posted: no channel to write to".into()),
            },
        };
        let comment = draft.map(|d| d.text.clone()).filter(|t| !t.trim().is_empty());
        // The name is a row's attribution; a person's share goes out under their own token and names nothing of the app.
        let req = ChatPostFileReq { target, thread, kind: ChatPostKind::Person, name: String::new(), node_id: node.to_string(), comment };
        let host = row.host.clone();
        Ok(self.owner_outs(|o| o.post(host, Posting::File(req)).into_iter().collect()))
    }

    /// A post's reply, text or file alike, through the owner's one outcome table. A hub that holds no token that posts as the
    /// person (never held, or Slack stopped accepting it): the Connect step takes the channel's place for the row shown, its
    /// post-as-you screen first, and the draft stays the row's. A post proved made clears its row's draft, one into the open
    /// thread reads the thread again whole, and a file's share says `shared <name> to <channel>` (its draft may have been
    /// empty, so nothing else would show it went).
    fn settle(&mut self, host: &HostKey, post: Posting, reply: PostReply, now: Instant) -> Vec<Out> {
        let (target, thread) = (post.target(), post.thread());
        let shown = self.rows.row().is_some_and(|r| &r.host == host && r.workspace_id == target.row);
        // A reply that comes late never replaces a Connect step that holds a pasted token (one re-paste is the cost).
        let holds_token = self.connect().is_some_and(Connect::holds_token);
        let mut outs = Vec::new();
        if shown && !holds_token && reply == PostReply::Refused(ChatCode::NoUserToken) {
            self.open_modal(Kind::Connect(Connect::for_post(host.clone(), self.login, target.workspace.clone())));
            // Which Slack app the workspace is connected to, so the screen names the one to keep.
            outs.push((host.clone(), OutgoingReq::ChatWorkspaces));
        }
        let unlinked = match &reply {
            PostReply::Posted(mentioned, unlinked) => told(mentioned, unlinked),
            _ => String::new(),
        };
        let mut made = None;
        outs.extend(self.owner_outs(|o| {
            made = o.on_posted(host, &post, reply, now);
            Vec::new()
        }));
        if let Some(row) = made {
            self.first_post |= !self.posted_before;
            self.posted_before = true;
            self.compose.clear(&ResultRowIdentity { host: host.clone(), workspace_id: row });
            if thread.is_some_and(|p| self.thread.as_ref().is_some_and(|t| t.is(host, target, p))) {
                outs.extend(self.restart_thread());
            }
            if let Posting::File(req) = &post {
                let name = req.node_id.rsplit('/').next().unwrap_or(&req.node_id).trim_start_matches("files:");
                self.notice = Some(format!("shared {name} to {}{unlinked}", self.rows.label(target.channel.as_str())));
            }
        }
        outs
    }

    /// Opens the picker for `row` and asks for the channels: for an unmapped row, or a mapped one (whose list also offers `No
    /// channel for this project`). Any other stand says its words instead. The channel's view is set aside, and its thread
    /// closed (a thread's Left key would otherwise give back the channel's view under the picker).
    pub(in crate::ui) fn open_picker(&mut self, row: Option<&ResultRowIdentity>) -> Result<Vec<Out>, String> {
        let start = self.rows.workspace().map(str::to_string);
        self.open_picker_at(row, start, false)
    }

    /// The picker, opening on `start`'s list when that workspace runs. It asks first which workspaces run. `away`: the Connect
    /// step of a row whose workspace failed opened it, to move the project into another (its stand stays `unconfigured`).
    fn open_picker_at(&mut self, row: Option<&ResultRowIdentity>, start: Option<String>, away: bool) -> Result<Vec<Out>, String> {
        let Some(row) = row.filter(|r| self.rows.row() == Some(*r)) else { return Err("no project is selected to choose a channel for".into()) };
        let mapped = match self.rows.stand() {
            Stand::Mapped => true,
            Stand::Unmapped => false,
            Stand::Unconfigured(_) if away => true,
            other => return Err(other.words(self.rows.host())),
        };
        if self.picker().is_some() {
            return Ok(Vec::new());
        }
        let current = self.watch_for(row).map(|t| (t.workspace.clone(), t.channel.clone(), self.rows.label(t.channel.as_str())));
        let picker = Picker::new(row.clone(), mapped, slack_app_name(self.login)).starting(start).current(current);
        self.open_modal(Kind::Picker(if away { picker.away_from_failed() } else { picker }));
        Ok(vec![(row.host.clone(), OutgoingReq::ChatWorkspaces)])
    }

    /// Right in the picker: the workspace under the cursor opens, and its channels are asked when it has no list yet or its
    /// list failed.
    pub(in crate::ui) fn picker_open(&mut self) -> Vec<Out> {
        let Some(p) = self.picker_mut() else { return Vec::new() };
        let host = p.row.host.clone();
        p.open().map(|workspace| vec![(host, OutgoingReq::ChatChannels { workspace })]).unwrap_or_default()
    }

    /// Left in the picker: the open workspace under the cursor closes, or the cursor goes to its workspace.
    pub(in crate::ui) fn picker_close(&mut self) {
        self.picker_mut().into_iter().for_each(Picker::close);
    }

    /// The picker ends, and the channel's view returns.
    fn close_picker(&mut self) -> bool {
        self.picker().is_some() && self.close_modal().is_some()
    }

    /// Escape: the picker closes and does not open by itself again for this row until the row or its link changes.
    pub(in crate::ui) fn dismiss_picker(&mut self) {
        if self.close_picker() {
            self.dismissed = self.rows.row().cloned();
        }
    }

    pub(in crate::ui) fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub(in crate::ui) fn picking(&self) -> bool {
        self.picker().is_some()
    }

    /// The picker's keys: Up and Down choose, typing narrows, and a channel link is picked as an entry is.
    pub(in crate::ui) fn picker_step(&mut self, down: bool) {
        self.picker_mut().into_iter().for_each(|p| p.step(down));
    }

    pub(in crate::ui) fn picker_edit(&mut self, edit: Edit) {
        if let Some(p) = self.picker_mut() {
            p.edit(edit);
        }
    }

    pub(in crate::ui) fn picker_enter(&mut self) -> Vec<Out> {
        // Enter on a closed workspace opens it as Right does (asking its list when it needs one), a pair in flight or not; on
        // every other row it picks, one pair at a time, and a workspace row picks nothing.
        let asks = self.picker_open();
        if !asks.is_empty() || self.pair_sent.is_some() {
            return asks;
        }
        let pick = self.picker_mut().and_then(Picker::enter);
        self.picked(pick)
    }

    pub(in crate::ui) fn picker_paste(&mut self, text: &str) -> Result<Vec<Out>, String> {
        if self.pair_sent.is_some() {
            return Err("setting this project's channel…".into());
        }
        let pick = self.picker_mut().map(|p| p.paste(text)).transpose()?;
        Ok(self.picked(pick))
    }

    /// What picking an entry sends: one `chat.pair` for a channel, or for none, and nothing more until its reply.
    fn picked(&mut self, pick: Option<Pick>) -> Vec<Out> {
        let (Some(pick), Some(row)) = (pick, self.picker().map(|p| p.row.clone())) else { return Vec::new() };
        let (workspace, channel) = match pick {
            Pick::Channel(c, workspace) => (workspace, Some(c)),
            Pick::Unpair(workspace) => (workspace, None),
            // New tokens: the Connect step takes the picker's place, and stays until the person leaves it.
            Pick::Reconnect => {
                self.open_modal(Kind::Connect(Connect::new(row.host, ChatUnconfigured::NotConnected, self.login, false)));
                return Vec::new();
            }
        };
        self.pair_sent = Some(row.clone());
        vec![(row.host, OutgoingReq::ChatPair { row: row.workspace_id, workspace, channel })]
    }

    /// A `chat.pair` was answered (`None`: it may have been carried out). Every answer makes the row resolve again, so the
    /// title and the watch follow what the hub now has. A pair made closes the picker that sent it, as does one that may have
    /// been made; a refusal leaves the list and says why. A picker opened since never closes on an older pick's reply, and
    /// words for a row no longer shown are not said.
    fn on_paired(&mut self, host: &HostKey, row: &str, channel: Option<&ChatChannel>, reply: Option<&ChatReply<ChatPairRes>>) {
        self.pair_sent = self.pair_sent.take().filter(|r| &r.host != host || r.workspace_id != row);
        self.rows.resolve_again(host, row);
        let ours = self.picker().is_some_and(|p| p.sent() && &p.row.host == host && p.row.workspace_id == row);
        let private = ours && channel.is_some_and(|c| self.picker().is_some_and(|p| p.is_private(c)));
        let words = match reply {
            Some(ChatReply::Refused(ChatCode::NoSuchChannel)) if ours => self.picker().map(Picker::no_such_channel),
            Some(reply) => {
                let app = match self.picker().filter(|_| ours) {
                    Some(p) => p.pair_app(),
                    None => self.app_name(host, self.owner.target().filter(|t| t.row == row).map(|t| t.workspace.as_str())),
                };
                pair_words(reply, private, &app, host)
            }
            None => Some("the channel may have been set: the panel's top line shows which one".into()),
        };
        if ours {
            self.picker_mut().into_iter().for_each(Picker::paired);
            if words.is_none() || reply.is_none() {
                self.close_picker();
                // A project set to no channel stays so until a person asks.
                if channel.is_none() {
                    self.dismissed = Some(ResultRowIdentity { host: host.clone(), workspace_id: row.to_string() });
                }
            }
        }
        self.notice = words.filter(|_| self.rows.wants(host, row));
    }

    /// What the body says instead of records: the picker, or, for an unmapped row, how to pick a channel, or that the channel
    /// is empty. While a pair is in flight, that it is.
    pub(in crate::ui) fn body(&self) -> Option<Body> {
        let mut body = match (self.modal.as_ref(), self.rows.stand()) {
            (Some(Modal { kind: Kind::Connect(c), scroll, .. }), _) => return Some(Body { scroll: *scroll, ..c.body() }),
            (Some(Modal { kind: Kind::Picker(p), scroll, .. }), _) => Body { scroll: *scroll, ..p.body() },
            (None, Stand::Unmapped) => Body::words("this project has no channel: press Enter to pick one"),
            (None, Stand::Mapped) if self.unreadable() => return Some(Body::words(&self.unreadable_words())),
            (None, _) if self.thread.is_none() && self.owner.no_messages() => return Some(Body::words("no messages")),
            _ => return None,
        };
        if self.pair_sent.is_some() {
            body.head = "setting this project's channel…".into();
        }
        Some(body)
    }

    /// The channel's view shows no record: the hub refused its watch `not_in_channel`, and the body says why instead.
    fn unreadable(&self) -> bool {
        self.thread.is_none() && self.rows.stand() == Stand::Mapped && self.owner.fill() == Some(Fill::Gap(Some(ChatCode::NotInChannel)))
    }

    /// Why the watched channel shows nothing and what to type in Slack: the hub refused its read `not_in_channel` (Slack's
    /// answer to an app that is not in the channel, and to one outside a private channel), so the connected Slack app was
    /// never invited there, or is a new app. A channel known only by its ID gets the address that opens it in a browser.
    fn unreadable_words(&self) -> String {
        let Some(t) = self.owner.target() else { return String::new() };
        let label = self.rows.label(t.channel.as_str());
        let channel = if label == t.channel.as_str() {
            format!("the channel with ID {label} (to find it, open app.slack.com/client/{}/{label} in your web browser)", t.workspace)
        } else {
            label
        };
        format!(
            "Your Slack app (the bot that reads the channel and posts for your agents) cannot read {channel}: Slack says it is not in that channel, or that the channel no longer exists. A private channel lets in only the Slack apps its members invite, and a new Slack app is in no channel until it is invited. To fix it, {}; this panel then shows the channel within two minutes.",
            invite(&self.app_name(self.rows.host(), Some(t.workspace.as_str())))
        )
    }

    /// The foot asks for the posting name; a name half typed stays.
    pub(super) fn ask_name(&mut self) {
        self.asking.get_or_insert_with(String::new);
    }

    /// The name typed so far, while the foot asks for one.
    pub(in crate::ui) fn asking(&self) -> Option<&str> {
        self.asking.as_deref()
    }

    /// A key edits the name being asked for; nothing when the foot is not asking. A paste with a newline or another control
    /// character, or one past `MAX_NAME` bytes of name, is refused whole with words (never joined or cut), the name as it was.
    pub(in crate::ui) fn edit_name(&mut self, edit: Edit) -> Result<(), &'static str> {
        let Some(name) = self.asking.as_mut() else { return Ok(()) };
        let add = match edit {
            Edit::Text(s) if s.chars().any(char::is_control) => return Err("not pasted: a name has no line breaks or other control characters"),
            Edit::Text(s) => s,
            Edit::Space => " ",
            Edit::Backspace => {
                name.pop();
                return Ok(());
            }
            Edit::Newline => return Ok(()),
        };
        if name.len() + add.len() > MAX_NAME {
            return Err("name is full: nothing added");
        }
        name.push_str(add);
        Ok(())
    }

    /// The foot stops asking (Escape, or the row, the link or the view it asked in is gone); the draft was never touched.
    pub(in crate::ui) fn cancel_name(&mut self) {
        self.asking = None;
    }

    /// The window's start: whether an earlier window on this computer had a post proved made.
    pub(in crate::ui) fn set_posted_before(&mut self, posted: bool) {
        self.posted_before = posted;
    }

    /// Whether a post from this drawer has been proved made on this computer.
    pub(in crate::ui) fn posted_before(&self) -> bool {
        self.posted_before
    }

    /// Whether the first post on this computer was proved since the last call, for State to keep it.
    pub(in crate::ui) fn take_first_post(&mut self) -> bool {
        std::mem::take(&mut self.first_post)
    }

    /// The words of the post outcome that has not yet been said.
    pub(in crate::ui) fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    /// The title: the channel, then the words of the outcome (the row's, or for a mapped row the fill's).
    pub(in crate::ui) fn title(&self) -> String {
        match self.modal.as_ref().map(|m| &m.kind) {
            Some(Kind::Connect(c)) => return c.title(),
            Some(Kind::Picker(p)) => return p.title(),
            None => {}
        }
        let host = self.rows.host();
        let words = match (self.rows.stand(), self.owner.fill()) {
            (Stand::Mapped, Some(Fill::Needed | Fill::Reading)) => Stand::Resolving.words(host),
            // The older pages are the channel's: a thread shows none of them.
            (Stand::Mapped, Some(Fill::Complete)) if self.thread.is_some() => String::new(),
            (Stand::Mapped, Some(Fill::Complete)) => self.owner.older_words().unwrap_or_default(),
            (Stand::Mapped, Some(Fill::Gap(Some(ChatCode::Unavailable)))) => Stand::stopped_words(host),
            // A target refused for good is asked again only at a row or link change.
            (Stand::Mapped, Some(Fill::Gap(Some(code)))) if dead(code) => code.text().into(),
            // The body says what to type in Slack.
            (Stand::Mapped, Some(Fill::Gap(Some(ChatCode::NotInChannel)))) => "your Slack app cannot read this channel".into(),
            (Stand::Mapped, Some(Fill::Gap(code))) => format!("not up to date: {}", code.map_or("no messages read yet", ChatCode::text)),
            (stand, _) => stand.words(host),
        };
        let workspace = self.rows.workspace_label();
        // The channel is the one the foot and a typed key use (`draft_target`): the watched one, or while a row that has come back
        // is not resolved the one it was drawn with, so a person never types where no word names the channel.
        let channel = self.rows.row().and_then(|r| self.draft_target(r)).map(|t| {
            let label = self.rows.label(t.channel.as_str());
            match &workspace {
                Some((w, true)) => format!("{w}:{} ", label.trim_start_matches('#')),
                Some((w, false)) => format!("{w} · {label} "),
                None => format!("{label} "),
            }
        }).unwrap_or_default();
        // Each phrase is its own: the thread's, then the link's and the watch's.
        let phrases: Vec<String> = self.thread.iter().map(Thread::words).chain([words]).filter(|w| !w.is_empty()).collect();
        let thread = if self.thread.is_some() { "· thread " } else { "" };
        format!(" chat · {channel}{thread}{}", if phrases.is_empty() { String::new() } else { format!("{} ", phrases.join(" · ")) })
    }

    /// What is new among the records the next layout draws, as the hub counts it (`view::News`). An open thread's own summary says no
    /// count: its replies are on the screen, and their line says which are new.
    pub(in crate::ui) fn mark_new(&mut self, counts: &super::PostCounts) {
        self.view.news = match &mut self.thread {
            Some(t) => News { from: t.new_from(counts), threads: Vec::new() },
            None => News {
                from: self.owner.new_from(counts),
                threads: self.owner.target().map_or_else(Vec::new, |t| counts.new_replies(self.rows.host(), t)),
            },
        };
    }

    /// Places the held records in `body` (the drawer's pixels) and shapes those that reach it, and returns the frame's
    /// rectangles for the drawer's `inside` (`view::ChatView::backs`), in painting order. They come only from this layout, so
    /// the frame cannot take the last frame's.
    pub(in crate::ui) fn layout(&mut self, fonts: &mut cosmic_text::FontSystem, body: ScreenRect, scale: f32, inside: ScreenRect) -> Vec<crate::ui::render::cells::CellQuad> {
        let now = chrono::Local::now();
        // The thread's records are its own; the channel's reader keeps the place it left.
        // A modal screen's own view holds no record; its body scrolls on its eased motion.
        if let Some(m) = self.modal.as_mut() {
            let rows = m.motion.spend_rows(std::time::Instant::now(), f32::from(self.body_end.1.max(1)));
            m.scroll = m.scroll.saturating_add_signed(rows as i16).min(self.body_end.0);
        }
        let records = if self.modal.is_some() || self.unreadable() { Vec::new() } else { self.thread.as_ref().map_or_else(|| held_records(&self.owner, &self.rows), Thread::records) };
        self.view.layout(fonts, &records, body, scale, now.timestamp(), *now.offset());
        // The placed records' files are the pictures wanted, under the watch of the row the frame follows.
        let at = self.rows.row().and_then(|r| Some((r.host.clone(), self.watch_for(r)?.clone())));
        let files = self.view.placed_times().filter_map(|ts| records.iter().find(|(r, _)| &r.ts == ts)).filter(|(_, deleted)| !deleted).flat_map(|(r, _)| r.files.iter().map(|f| (r.workspace.as_str(), r.channel.as_str(), f)));
        self.pictures.place(at.as_ref().map(|(h, t)| (h, t)), files, Instant::now());
        if self.thread.is_none() && self.modal.is_none() {
            self.owner.anchored(self.view.anchor.as_ref().map(|a| a.0.clone()));
            self.owner.reaches(self.view.at_oldest);
        }
        // A body with no height places no text, so nothing of the channel, or of the thread, is on screen to have been read.
        let read = self.modal.is_none() && body.h > 0.0;
        self.owner.shown(self.thread.is_none() && read);
        if let Some(t) = self.thread.as_mut().filter(|_| !read || self.view.anchor.is_some()) {
            t.look_away();
        }
        self.view.backs(inside)
    }

    /// A key or the wheel asks to move the reader through the records (`view::ChatView::scroll`).
    /// Over a modal screen the key or the wheel scrolls its body instead (PageUp, PageDown, the wheel, Alt+Up and Alt+Down alike).
    pub(in crate::ui) fn scroll(&mut self, up: bool, step: Step, now: Instant, length: Duration) {
        if self.modal.is_some() {
            self.scroll_modal(up, step, now, length);
        } else {
            self.view.scroll(up, step, now, length);
        }
    }

    /// Whether the reader's scroll is still arriving, so frames must keep coming.
    pub(in crate::ui) fn moving(&self) -> bool {
        self.view.moving() || self.modal.as_ref().is_some_and(|m| m.motion.moving())
    }

    /// A mark key moves the mark (`view::ChatView::mark`).
    pub(in crate::ui) fn mark(&mut self, older: bool, now: Instant, length: Duration) {
        self.view.mark(older, now, length);
    }

    /// The reader asks for the newest.
    pub(in crate::ui) fn latest(&mut self) {
        self.view.latest();
    }

    /// ArrowRight: opens the marked message's thread. The channel's view is parked in it, so its position and mark return at close;
    /// the owner holds no anchor and asks for no page meanwhile. Nothing while a thread is open or none is marked.
    pub(in crate::ui) fn open_thread(&mut self) -> Vec<Out> {
        let Some(row) = self.rows.row().cloned() else { return Vec::new() };
        let (Some(mark), Some(target), None) = (self.view.mark.clone(), self.watch_for(&row), &self.thread) else { return Vec::new() };
        let Some((parent, deleted)) = self.owner.records().into_iter().find(|(r, _)| r.ts == mark) else { return Vec::new() };
        self.thread = Some(Thread::new(row.host, target.clone(), parent.clone(), deleted, self.parked_view()));
        self.owner.anchored(None);
        self.owner.reaches(false);
        self.thread_outs(Thread::start)
    }

    /// The channel's view, set aside for a thread. Nothing selectable is parked: a press made in the thread could not
    /// clear a selection held in the view parked behind it, and it would come back at close. Nothing owed is parked either.
    fn parked_view(&mut self) -> super::view::ChatView {
        let mut view = std::mem::take(&mut self.view);
        view.park();
        view
    }

    /// Escape: closes the open thread; the channel's view returns, its mark on the parent or, if that gave way, passed on.
    pub(in crate::ui) fn close_thread(&mut self) -> bool {
        let Some(t) = self.thread.take() else { return false };
        t.reading.iter().for_each(|req| self.flight.abandon(t.host(), req));
        self.view = t.parked;
        self.owner.reserve(0);
        true
    }

    /// The one restart of the open thread's walk: the read in flight is given up first (an equal reply still coming can then
    /// never be taken as the restart's answer), then the first page is asked for.
    fn restart_thread(&mut self) -> Vec<Out> {
        self.give_up_read();
        self.thread_outs(Thread::start)
    }

    /// ArrowLeft: closes the open thread as Escape does, but only while `row`'s draft is empty; whether it closed.
    pub(in crate::ui) fn leave_thread(&mut self, row: Option<&ResultRowIdentity>) -> bool {
        !row.and_then(|r| self.compose.draft(r)).is_some_and(|d| !d.text.is_empty()) && self.close_thread()
    }

    /// The open thread's read in flight is given up, so one held behind it is cancelled and its reply, if it comes, is dropped.
    fn give_up_read(&mut self) {
        if let Some((host, req)) = self.thread.as_mut().and_then(|t| t.reading.take().map(|r| (t.host().clone(), r))) {
            self.flight.abandon(&host, &req);
        }
    }

    /// Runs `f` on the open thread, tells the owner how much of the bound it holds, and sends its reads through the set.
    fn thread_outs(&mut self, f: impl FnOnce(&mut Thread) -> Vec<Out>) -> Vec<Out> {
        let outs = self.thread.as_mut().map(f).unwrap_or_default();
        self.owner.reserve(self.thread.as_ref().map_or(0, Thread::len));
        self.flight.send(outs)
    }

    #[cfg(test)]
    pub(super) fn point_at(&self, ts: &Ts, line: usize, byte: usize) -> Option<(f32, f32)> {
        self.view.point_at(ts, line, byte)
    }

    #[cfg(test)]
    pub(super) fn thread_len(&self) -> usize {
        self.thread.as_ref().map_or(0, Thread::len)
    }

    /// A left press at `at`: on a tile it is kept, and its release may open the picture (`release_tile`).
    pub(in crate::ui) fn press_tile(&mut self, at: (f32, f32)) {
        self.tile_pressed = self.view.tile_at(at).map(|t| (at, t));
    }

    /// The left button's release at `at` opens the pressed tile's picture in the preview (`open`) when it is on that tile
    /// still, within `CLICK_SLOP_PX` of the press: a drag that starts on a tile opens nothing.
    pub(in crate::ui) fn release_tile(&mut self, at: (f32, f32), now: Instant) -> Vec<Out> {
        let Some((from, t)) = self.tile_pressed.take() else { return Vec::new() };
        let still = (at.0 - from.0).abs() <= CLICK_SLOP_PX && (at.1 - from.1).abs() <= CLICK_SLOP_PX;
        if !still || self.view.tile_at(at).is_none_or(|u| u.file != t.file) {
            return Vec::new();
        }
        self.open(&t.workspace, &t.channel, &t.file, now)
    }

    /// `chat.open_image`: opens the marked message's first picture; the words when there is none to open.
    pub(in crate::ui) fn open_marked(&mut self, now: Instant) -> Result<Vec<Out>, &'static str> {
        let mark = self.view.mark.clone().ok_or("no message marked: ArrowUp marks one")?;
        let records = self.thread.as_ref().map_or_else(|| held_records(&self.owner, &self.rows), Thread::records);
        let (r, _) = records.into_iter().find(|(r, deleted)| r.ts == mark && !deleted).ok_or("the marked message has no picture")?;
        let f = r.files.iter().find(|f| f.is_picture()).ok_or("the marked message has no picture")?;
        let (ws, ch, file) = (r.workspace.clone(), r.channel.clone(), f.id.clone());
        Ok(self.open(&ws, &ch, &file, now))
    }

    /// Asks for `file`'s original, when it is of the watched channel of the row the frame follows: it replaces any open still
    /// wanted, and only one original is in flight (`ChatPictures::open`). The reply is installed by State (`take_opened`).
    /// The status line says `opening the picture…` while it comes, or why nothing was asked.
    fn open(&mut self, workspace: &str, channel: &str, file: &str, now: Instant) -> Vec<Out> {
        if self.rows.unconfirmed().is_some() {
            self.notice = Some("picture not opened: the project's channel is being read again; try again in a moment".into());
            return Vec::new();
        }
        let target = self.rows.row().cloned().and_then(|row| Some((row.host.clone(), self.watch_for(&row)?.clone())));
        let Some((host, target)) = target.filter(|(_, t)| t.workspace == workspace && t.channel.as_str() == channel) else {
            self.notice = Some("picture not opened: its channel is no longer the one shown".into());
            return Vec::new();
        };
        match self.pictures.open(&host, &target, file) {
            Ok(()) => self.notice = Some("opening the picture…".into()),
            Err(words) => {
                self.notice = Some(words);
                return Vec::new();
            }
        }
        self.pictures.asks(now)
    }

    /// The opened picture's original as it came, for State to hand to the window's bounded child, once: the row it was opened
    /// for, and its bytes, with the number of the child's job it becomes.
    pub(in crate::ui) fn take_opened(&mut self) -> Option<(u64, ResultRowIdentity, Vec<u8>)> {
        self.pictures.take_opened().map(|(number, host, workspace_id, bytes)| (number, ResultRowIdentity { host, workspace_id }, bytes))
    }

    /// Whether the child's job `number` is of the newest picture opened: an older one's outcome is dropped unsaid.
    pub(in crate::ui) fn is_newest_picture(&self, number: u64) -> bool {
        self.pictures.is_newest(number)
    }

    /// The chat is not shown: no record is prepared, and a screen, a thread or a name being asked for ends.
    pub(in crate::ui) fn hide(&mut self) {
        self.close_modal();
        self.close_thread();
        self.cancel_name();
        self.cover();
    }

    /// The drawer is the chat's and out of sight, under the Queue: no record is prepared and none counts as seen, and what the
    /// person left in it stands as it was.
    pub(in crate::ui) fn cover(&mut self) {
        self.pictures.place(None, [], Instant::now());
        self.owner.shown(false);
        if let Some(t) = self.thread.as_mut() {
            t.look_away();
        }
        self.view.hide();
    }

    /// The channel whose newest post the drawer shows (`ChatOwner::at_newest`): the strip draws no count for it.
    pub(in crate::ui) fn at_newest(&self) -> Option<(&HostKey, &ChatTarget)> {
        self.owner.at_newest()
    }

    /// What tells the hub the person has seen the channel's newest post (`ChatOwner::seen`), or the open thread's newest reply
    /// (`Thread::shown`), asked after each frame's layout.
    pub(in crate::ui) fn seen(&mut self, counts: &super::PostCounts, now: Instant) -> Vec<Out> {
        self.kept = self.owner.target().and_then(|t| counts.why_kept(self.rows.host(), t));
        // As the channel's records, a thread with no height for its body, or under a modal screen, is not on the screen.
        if self.thread.is_none() || self.modal.is_some() || self.view.body().is_none_or(|b| b.h <= 0.0) {
            return self.owner.seen(counts).into_iter().collect();
        }
        let at_newest = self.view.anchor.is_none();
        self.thread_outs(|t| t.shown(counts, at_newest, now))
    }

    /// The selection's view calls: a press, the drag and the copy (`view::ChatView`).
    pub(in crate::ui) fn hit(&self, at: (f32, f32)) -> Option<ChatHit> {
        self.view.hit(at)
    }

    pub(in crate::ui) fn press(&mut self, hit: Option<ChatHit>) -> bool {
        self.view.press(hit)
    }

    pub(in crate::ui) fn extend_drag(&mut self, at: (f32, f32)) -> bool {
        self.view.extend_drag(at)
    }

    pub(in crate::ui) fn release(&mut self) {
        self.view.release();
    }

    /// What `chat.copy_selection` copies (`view::ChatView::copy_text`).
    pub(in crate::ui) fn copy_text(&self) -> Option<String> {
        self.view.copy_text()
    }

    pub(in crate::ui) fn areas(&self) -> Vec<crate::ui::render::text::ExtraArea<'_>> {
        self.view.areas()
    }

    /// The frame's thumbnails, drawn over the tiles' boxes (`view::ChatView::backs`) and under the text: `paint` is called once
    /// for each held picture the placed records show, with its texture (made by `make` at its first draw), the body to clip to and
    /// the rectangles it is drawn in (`ChatPictures::draw`). Nothing while the chat is hidden or shows no row.
    pub(in crate::ui) fn paint_thumbs<E>(
        &mut self,
        make: impl Fn(&image::RgbaImage) -> Option<crate::ui::render::quad::Quad>,
        paint: impl FnMut(&mut crate::ui::render::quad::Quad, ScreenRect, &[ScreenRect]) -> Result<(), E>,
    ) -> Result<(), E> {
        let (Some(body), Some(host)) = (self.view.body(), self.rows.row().map(|r| r.host.clone())) else { return Ok(()) };
        self.pictures.draw(&host, self.view.tiles(), body, make, paint)
    }

    /// The watched channel, if `row` (host and id) is the row the frame follows: a watch is ever the followed row's, so
    /// a row the frame has not yet moved to has none.
    fn watch_for(&self, row: &ResultRowIdentity) -> Option<&ChatTarget> {
        (self.rows.row() == Some(row)).then(|| self.owner.target()).flatten()
    }

    /// The channel `row`'s next draft begins in: the watched one or, until its resolve is answered, the one it was drawn with.
    /// A draft is typed in either; only its sending waits (`may_post`).
    fn draft_target(&self, row: &ResultRowIdentity) -> Option<ChatTarget> {
        let drawn = || self.rows.unconfirmed().filter(|_| self.rows.row() == Some(row));
        self.watch_for(row).cloned().or_else(|| drawn().map(|u| ChatTarget { row: row.workspace_id.clone(), workspace: u.workspace.to_string(), channel: u.channel.clone() }))
    }

    /// The person edits the draft of `row`, the row the chat shows at the key (not the last frame's, which a row switch has
    /// not yet moved). A draft begins in `draft_target`'s channel, only for the row the frame follows; a refusal is the
    /// status line's words.
    pub(in crate::ui) fn edit(&mut self, row: Option<&ResultRowIdentity>, edit: Edit) -> Result<(), &'static str> {
        let Some(row) = row else { return Err("no project is selected to write to") };
        // A paste in the Connect step is a token: it is never typed into a draft, which Enter would post.
        if self.in_setup() {
            return Err("connect Slack first");
        }
        if self.owner.posting_row() == Some((&row.host, row.workspace_id.as_str())) {
            return Err("posting…");
        }
        let dest = self.draft_target(row);
        self.compose.edit(row, dest.as_ref().map(|t| (t, self.thread.as_ref().map(Thread::parent_ts))), edit)
    }

    /// Rows a listing retired lose their drafts and their remembered channel.
    pub(in crate::ui) fn retire(&mut self, rows: &[ResultRowIdentity]) {
        self.compose.retire(rows);
        self.rows.forget(rows);
    }

    /// What the compose rows are made of, while a channel is known to write to: the shown row's draft and where it goes
    /// (`reply in thread of h:mm AM`, the parent's time with its date before it for another day, `project::when`, then
    /// ` in <channel>` when the draft's channel is not the one the title names (`draft_target`), or
    /// `to <channel>`, the channel the title names, with no workspace before it), else where the next draft would go: the open thread, or the
    /// channel the title names. The foot is silent only when the destination is what the title shows: no thread in the draft,
    /// none open, and the draft's channel the one the title names.
    pub(in crate::ui) fn compose_text(&self, focused: bool) -> Option<ComposeText> {
        let now = chrono::Local::now();
        self.compose_text_at(focused, now.timestamp(), *now.offset())
    }

    /// `compose_text` at a given time and offset, which the parent's time in `reply in thread of` is shown against.
    pub(super) fn compose_text_at(&self, focused: bool, now: i64, offset: chrono::FixedOffset) -> Option<ComposeText> {
        if self.modal.is_some() {
            return None;
        }
        if let Some(name) = &self.asking {
            return Some(ComposeText::asking(name, focused));
        }
        let draft = self.rows.row().and_then(|r| self.compose.draft(r));
        let shown = self.rows.row().and_then(|r| self.draft_target(r));
        let dest = draft.map(|d| &d.dest).or(shown.as_ref())?;
        // With no draft, the line names where the next one would go: the open thread's parent.
        let thread = draft.map_or_else(|| self.thread.as_ref().map(Thread::parent_ts), |d| d.thread.as_ref());
        let elsewhere = shown.as_ref().map(|t| t.channel.as_str()) != Some(dest.channel.as_str());
        let to = match thread {
            // A thread draft says its channel too when the title has moved to another one: the post goes where it was begun.
            Some(p) => {
                let at = if elsewhere { format!(" in {}", self.rows.label(dest.channel.as_str())) } else { String::new() };
                Some(format!("reply in thread of {}{at}", super::project::when(p.as_str(), now, offset)))
            }
            None if self.thread.is_none() && !elsewhere => None,
            None => Some(format!("to {}", self.rows.label(dest.channel.as_str()))),
        };
        let as_person = self.rows.row().and_then(|r| self.posts_as_person.get(&r.host).copied());
        let mut text = ComposeText::of(draft.map(|d| d.text.as_str()), to, focused, as_person, self.rows.host(), !self.posted_before);
        if let ComposeText::Hint { kept, .. } = &mut text {
            *kept = self.kept;
        }
        Some(text)
    }

    pub(in crate::ui) fn set_foot(&mut self, rows: u16) {
        self.foot = rows;
    }

    pub(in crate::ui) fn foot(&self) -> u16 {
        self.foot
    }

    /// The wanted row's draft: its text and the channel it goes to.
    #[cfg(test)]
    pub(super) fn draft(&self) -> Option<(&str, &str)> {
        let d = self.compose.draft(self.rows.row()?)?;
        Some((d.text.as_str(), d.dest.channel.as_str()))
    }

    /// The anchor the owner holds for the trim.
    #[cfg(test)]
    pub(super) fn owner_anchor(&self) -> Option<sot_protocol::chat::Ts> {
        self.owner.anchor_held()
    }

    /// A test places the reader at the oldest record, as a frame's layout would.
    #[cfg(test)]
    pub(super) fn reach_oldest(&mut self, yes: bool) {
        self.owner.reaches(yes);
    }

    #[cfg(test)]
    pub(super) fn held(&self) -> usize {
        held_records(&self.owner, &self.rows).len()
    }

    #[cfg(test)]
    pub(super) fn placed_tops(&self) -> Vec<f32> {
        self.view.placed_tops()
    }

    /// The body the last layout placed the records in.
    #[cfg(test)]
    pub(super) fn records_body(&self) -> Option<ScreenRect> {
        self.view.body()
    }

    /// How many held pictures have a texture on the GPU.
    #[cfg(test)]
    pub(super) fn textures(&self) -> usize {
        self.pictures.textures()
    }

    /// The tiles the last layout placed in the body.
    #[cfg(test)]
    pub(super) fn tiles(&self) -> Vec<super::view::Tile> {
        self.view.tiles()
    }

    #[cfg(test)]
    pub(super) fn placed_text(&self) -> Vec<String> {
        self.view.placed_text()
    }

    #[cfg(test)]
    pub(super) fn marked(&self) -> Option<sot_protocol::chat::Ts> {
        self.view.mark.clone()
    }

    #[cfg(test)]
    pub(super) fn following(&self) -> bool {
        self.view.anchor.is_none()
    }

    #[cfg(test)]
    pub(super) fn fill(&self) -> Option<Fill> {
        self.owner.fill()
    }

    /// Runs `f` on the owner. A read the owner dropped (its watch stopped or replaced, or its link changed) is given up before
    /// the outs are sent, so a read `f` itself asks for is never cancelled by the same call; a read answered is already out
    /// of the set. The check compares reads by value, so an owner call must not give a read up and ask for an equal one in
    /// the same call.
    fn owner_outs(&mut self, f: impl FnOnce(&mut ChatOwner) -> Vec<Out>) -> Vec<Out> {
        let before = [self.owner.reading(), self.owner.paging()];
        let watched = self.owner.target().cloned();
        let outs = f(&mut self.owner);
        // A thread lives only under its channel's watch: a watch replaced by another channel's or stopped closes it.
        if self.owner.target() != watched.as_ref() {
            self.close_thread();
        }
        for (host, req) in before.into_iter().flatten().filter(|b| Some(b) != self.owner.reading().as_ref() && Some(b) != self.owner.paging().as_ref()) {
            self.flight.abandon(&host, &req);
        }
        if let Some((outcome, file)) = self.owner.take_report() {
            self.notice = post_words(&outcome, file, self.rows.host());
        }
        self.flight.send(outs)
    }
}
