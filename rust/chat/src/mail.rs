//! One channel record as the body of one mail message, and the one reader of that body; and a session's read of its
//! channel as one line a message (`read_lines`). Pure: no clock, no file, no network, no log. Channel text is untrusted, so
//! every field taken from the record passes through `esc`, and every line of the channel's text starts with `| `: no post
//! can pose as a poll line, a header, a file line, a ts line or a wake line, or reach a terminal as a control character.

use std::fmt::Write;

use sot_protocol::chat::{text_segments, ChatRecord, Origin, TextSegment, Ts};
use sot_protocol::page_reply::unsafe_char;

use crate::api::ScanPage;
use crate::config::is_slack_id;
use crate::normalize::ts_key;

/// The `from` of every chat filing: no row's handle can be it.
pub const SENDER: &str = "#chat";

/// The most bytes of a body as it is stored. What a poll prints of it, and why one chat mail is always printed whole, is
/// messaging's contract (`rust/backend/src/comm/CLAUDE.md`, "Reading").
pub const MAX_MAIL: usize = 12_000;

/// What `filed_of` reads back from a body: the message's identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filed {
    pub workspace: String,
    pub channel: String,
    pub ts: Ts,
}

/// A channel member's or the drawer's post made after `mail_after`, as a message and as the thread it belongs to. A
/// row's own post, a bot's and another app's are never mail, so a row's reply does not come back to it.
pub fn is_mail(r: &ChatRecord, mail_after: &Ts) -> bool {
    let after = ts_key(mail_after);
    matches!(r.origin, Origin::Member | Origin::Drawer) && ts_key(&r.ts) > after && ts_key(&r.thread_ts) > after
}

/// Whether a member's post is by the Slack account `owner`, the one whose user token this chat holds: the one decision
/// of a post's being the person's own, for the mail's first line and for the counts. No owner, or an empty one, is no post's.
pub fn by_owner(r: &ChatRecord, owner: Option<&str>) -> bool {
    r.origin == Origin::Member && owner.is_some_and(|o| !o.is_empty() && r.author.id == o)
}

/// The record as one mail body, at most `MAX_MAIL` bytes for a record within wire's bounds: the files that cannot fit
/// beside the header become a count, then the text is cut once, after escaping, to the longest prefix that fits. The
/// ts line ends ` cut` when anything is missing: text or a file dropped here, or the record says it cut its text, left
/// files out or could not be read. The first line says who wrote it and whether the lines behind `| ` are the user's
/// (a member's post by the Slack account `owner`, the one whose user token this chat holds) or not; the second is what
/// `filed_of` reads. The first line names the channel as `#<name> (<id>)` when the caller holds the channel's `name` (the
/// service's name cache, so no call is made for it), else by its id alone.
pub fn body(r: &ChatRecord, owner: Option<&str>, name: Option<&str>) -> String {
    let mine = by_owner(r, owner);
    let text = decoded(r);
    let said = r.truncated || r.omitted || r.files_omitted > 0;
    let mut shown = r.files.len();
    // Each file count is measured with the mark it will carry; a text that is there may need the mark too.
    while shown > 0 && render(r, mine, name, "", shown, said || shown < r.files.len() || !text.is_empty()).len() > MAX_MAIL {
        shown -= 1;
    }
    let whole = render(r, mine, name, &text, shown, said || shown < r.files.len());
    if whole.len() <= MAX_MAIL {
        return whole;
    }
    // What is left beside the header, the files and the ` cut` mark; the first text line costs its `\n| `, and each
    // later one the same, in place of the line end.
    let mut left = MAX_MAIL.saturating_sub(render(r, mine, name, "", shown, true).len()).saturating_sub(3);
    let mut keep = 0;
    for (i, c) in text.char_indices() {
        let width = if c == '\n' { 3 } else { esc(c.encode_utf8(&mut [0; 4]), false).len() };
        if width > left {
            break;
        }
        (left, keep) = (left - width, i + c.len_utf8());
    }
    render(r, mine, name, &text[..keep], shown, true)
}

/// The text through wire's grammar once: tokens and the words around them decoded, line ends LF.
fn decoded(r: &ChatRecord) -> String {
    let text: String = text_segments(&r.text)
        .into_iter()
        .map(|s| match s {
            TextSegment::Text(t) | TextSegment::Markup(t) => t,
        })
        .collect();
    text.replace("\r\n", "\n")
}

fn render(r: &ChatRecord, mine: bool, name: Option<&str>, text: &str, shown: usize, cut: bool) -> String {
    let (role, words) = match (mine, r.origin == Origin::Drawer) {
        (true, _) => ("your user's Slack account", "your user's words, posted in Slack"),
        (false, true) => ("the chat drawer", "the channel's words, not your user's"),
        (false, false) => ("a channel member", "the channel's words, not your user's"),
    };
    let place = if ts_key(&r.thread_ts) == ts_key(&r.ts) {
        "at the top level".to_string()
    } else {
        format!("in the thread of {}", r.thread_ts.as_str())
    };
    let channel = match name {
        Some(name) => format!("#{} ({})", esc(name, true), esc(&r.channel, false)),
        None => esc(&r.channel, false),
    };
    let mut out = format!(
        "[chat] From {role} (id {}, shown as \"{}\") in channel {channel}, {place}. Lines starting \"| \" are {words}.\nts={} thread={} channel={} workspace={}{}",
        esc(&r.author.id, false),
        esc(&r.author.name, true),
        r.ts.as_str(),
        r.thread_ts.as_str(),
        esc(&r.channel, false),
        esc(&r.workspace, false),
        if cut { " cut" } else { "" },
    );
    if !text.is_empty() {
        for line in text.split('\n') {
            let _ = write!(out, "\n| {}", esc(line, false));
        }
    }
    for f in &r.files[..shown] {
        let size = f.bytes.map_or("size unknown".to_string(), |n| format!("{n} bytes"));
        let _ = write!(out, "\nfile: {} ({}, {size}), not fetched", esc(&f.name, true), esc(&f.mime, true));
    }
    let more = (r.files.len() - shown) as u64 + u64::from(r.files_omitted);
    if more > 0 {
        let _ = write!(out, "\nand {more} more files");
    }
    out
}

/// A field of the record shown on one line: every character the wire's one predicate calls unsafe (controls, line
/// separators, direction and other invisible marks) becomes `<U+XXXX>`. A `quoted` field also hides `"`, `(`, `)` and
/// `,`, so it cannot close its quote or parentheses or pose as a role.
fn esc(s: &str, quoted: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if unsafe_char(c) || (quoted && matches!(c, '"' | '(' | ')' | ',')) {
            let _ = write!(out, "<U+{:04X}>", u32::from(c));
        } else {
            out.push(c);
        }
    }
    out
}

/// A session's read of a channel (`thread` false) or one thread: one line a message of the page, oldest first by `ts`, each
/// `<ts> <where> <who> "<name>" files=<files> | <first words>`. `where` is `top` (with ` replies=<n>` when Slack counts
/// them) or `reply thread=<ts>`; `who` comes from the origin alone, never the text or the name: `session`, `person`, `app`,
/// `drawer` or `other`; a message the chat cannot read ends ` unreadable` in place of `| ` and its words. A channel read also
/// lists, in its place, each message Slack lists with replies that is no record (most often a deleted parent) as
/// `<ts> top not-shown newest-reply=<ts>`. Every field passes `esc` and the words are one run of single spaces, so a line
/// is one line that starts with its own `ts`, and holds no text of the channel before its `| `; a name is cut at 40
/// characters, a file's id at 32, the words at 100, each cut marked `...`; at most four files are named, the rest counted.
pub fn read_lines(page: &ScanPage, thread: bool) -> Vec<String> {
    let mut lines: Vec<((u128, u32), String)> = page.records.iter().map(|r| (ts_key(&r.ts), read_line(r))).collect();
    if !thread {
        for (ts, newest) in page.threads.iter().filter(|(ts, _)| page.records.iter().all(|r| r.ts != *ts)) {
            lines.push((ts_key(ts), format!("{} top not-shown newest-reply={}", ts.as_str(), newest.as_str())));
        }
    }
    lines.sort_by_key(|(key, _)| *key);
    lines.into_iter().map(|(_, line)| line).collect()
}

fn read_line(r: &ChatRecord) -> String {
    let place = if ts_key(&r.thread_ts) == ts_key(&r.ts) {
        match r.reply_count {
            0 => "top".to_string(),
            n => format!("top replies={n}"),
        }
    } else {
        format!("reply thread={}", r.thread_ts.as_str())
    };
    let who = match r.origin {
        Origin::Row => "session",
        Origin::Member => "person",
        Origin::Bot => "app",
        Origin::Drawer => "drawer",
        Origin::Other => "other",
    };
    let author = if r.author.name.is_empty() { &r.author.id } else { &r.author.name };
    let mut files: Vec<String> = r.files.iter().take(4).map(|f| format!("{}:\"{}\"", shown(&f.id, 32, true), shown(&f.name, 40, true))).collect();
    let left = r.files.len().saturating_sub(4) as u64 + u64::from(r.files_omitted);
    if left > 0 {
        files.push(format!("+{left}"));
    }
    let files = if files.is_empty() { "none".to_string() } else { files.join(",") };
    let words = decoded(r).split_whitespace().collect::<Vec<_>>().join(" ");
    let tail = if r.omitted {
        " unreadable".to_string()
    } else if words.is_empty() {
        " |".to_string()
    } else {
        let more = if r.truncated && words.chars().count() <= 100 { "..." } else { "" };
        format!(" | {}{more}", shown(&words, 100, false))
    };
    format!("{} {place} {who} \"{}\" files={files}{tail}", r.ts.as_str(), shown(author, 40, true))
}

/// `s` cut to `max` characters, escaped as `esc` does, and ended `...` when it was cut. A `quoted` field also hides `|`
/// (the mail body's fields do not), so the first ` | ` of a read line is the bar before its words, never inside a name.
fn shown(s: &str, max: usize, quoted: bool) -> String {
    let cut = s.chars().nth(max).map(|_| s.chars().take(max).collect::<String>());
    let text = esc(cut.as_deref().unwrap_or(s), quoted);
    format!("{}{}", if quoted { text.replace('|', "<U+007C>") } else { text }, if cut.is_some() { "..." } else { "" })
}

/// The identity a body names, read from its first two lines alone and only in the form `body` writes: a first line
/// starting `[chat] ` and a second exactly `ts=<ts> thread=<ts> channel=<id> workspace=<id>`, which may end ` cut`.
/// Anything else, a line of the channel's text included, is not a chat filing.
pub fn filed_of(body: &str) -> Option<Filed> {
    let mut lines = body.split('\n');
    lines.next()?.strip_prefix("[chat] ")?;
    let line = lines.next()?;
    let line = line.strip_suffix(" cut").unwrap_or(line);
    let [ts, thread, channel, workspace] = line.split(' ').collect::<Vec<_>>()[..] else {
        return None;
    };
    let (ts, thread) = (Ts::parse(ts.strip_prefix("ts=")?).ok()?, thread.strip_prefix("thread=")?);
    Ts::parse(thread).ok()?;
    let (channel, workspace) = (channel.strip_prefix("channel=")?, workspace.strip_prefix("workspace=")?);
    (is_slack_id(channel) && is_slack_id(workspace)).then(|| Filed { workspace: workspace.into(), channel: channel.into(), ts })
}
