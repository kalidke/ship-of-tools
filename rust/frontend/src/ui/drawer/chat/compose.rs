//! The chat draft: what the person typed, one per canonical row, with the destination it was begun in. It never escapes
//! its text (chat's door does, B5l); it holds only what `post_text_fits` admits, so the post reads back whole.

use std::collections::HashMap;

use sot_protocol::chat::{post_text_fits, Ts};
use sot_protocol::ops::ChatTarget;

use crate::ui::chrome::{cell_lines, wrap_status};
use crate::ui::ResultRowIdentity;
use super::row_channel::computer;

/// The draft rows of the compose block; a row naming where the draft goes (the thread, or a channel the title does not
/// name) and how many rows are not shown follows them, when there is something to say.
const DRAFT_ROWS: usize = 3;

#[derive(Debug, PartialEq)]
pub(in crate::ui) enum Edit<'a> {
    /// Typed or pasted text.
    Text(&'a str),
    Space,
    Backspace,
    Newline,
}

/// What was typed and where it goes. The destination, the channel and the thread when one was open, is fixed at the first character.
pub(super) struct Draft {
    pub text: String,
    pub dest: ChatTarget,
    pub thread: Option<Ts>,
}

#[derive(Default)]
pub(super) struct Compose {
    drafts: HashMap<ResultRowIdentity, Draft>,
}

/// Typed or pasted text as the draft keeps it: CR LF and CR are LF, and every control character (C0, DEL and C1) but LF
/// and tab is dropped, which is exactly what the drawer cannot show (it draws each as U+FFFD, and each C0 costs six
/// bytes of the record's JSON).
fn clean(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

impl Compose {
    /// Applies `edit` to `row`'s draft, begun in `dest` (`ChatDrawer::draft_target`: the channel watched or drawn, with the thread open, if any) when there
    /// is none. A refusal is the status line's words; the draft is then as it was.
    pub(super) fn edit(&mut self, row: &ResultRowIdentity, dest: Option<(&ChatTarget, Option<&Ts>)>, edit: Edit) -> Result<(), &'static str> {
        let add = match edit {
            Edit::Text(s) => clean(s),
            Edit::Space => " ".into(),
            Edit::Newline => "\n".into(),
            Edit::Backspace => {
                if let Some(d) = self.drafts.get_mut(row) {
                    d.text.pop();
                    if d.text.is_empty() {
                        self.drafts.remove(row);
                    }
                }
                return Ok(());
            }
        };
        if add.is_empty() {
            return Ok(());
        }
        let Some((dest, thread)) = self.drafts.get(row).map(|d| (&d.dest, d.thread.as_ref())).or(dest) else {
            return Err("no channel to write to");
        };
        let text = self.drafts.get(row).map_or_else(String::new, |d| d.text.clone()) + &add;
        if !post_text_fits(&text) {
            return Err("draft is full: nothing added");
        }
        let (dest, thread) = (dest.clone(), thread.cloned());
        self.drafts.insert(row.clone(), Draft { text, dest, thread });
        Ok(())
    }

    /// A post was made: the row's draft is done.
    pub(super) fn clear(&mut self, row: &ResultRowIdentity) {
        self.drafts.remove(row);
    }

    /// Rows a listing retired lose their drafts.
    pub(super) fn retire(&mut self, rows: &[ResultRowIdentity]) {
        self.drafts.retain(|row, _| !rows.contains(row));
    }

    pub(super) fn draft(&self, row: &ResultRowIdentity) -> Option<&Draft> {
        self.drafts.get(row)
    }
}

/// What the compose rows are made of: the draft's lines (the cursor block ends the last while the drawer has focus) and
/// where it goes when the title does not say it (`reply in thread of h:mm AM`, the parent's time with its date before it
/// for another day, or `to <channel>` for a channel the title does not name).
pub(in crate::ui) enum ComposeText {
    Draft { lines: Vec<String>, to: Option<String> },
    /// The foot asks for the posting name: the name typed, with the cursor block while focused.
    Name(String),
    /// Nothing typed and nothing to say of the destination: what to do and, until this computer's first post, how the post
    /// appears and the chord that changes the project's channel (`explain`); then why a count is not cleared from Slack (`kept`).
    Hint { focused: bool, as_person: Option<bool>, host: String, explain: bool, kept: Option<&'static str> },
}

/// What an empty draft shows after `> `; under it, until this computer's first post, how the post appears and how the channel
/// is changed (the chord is the default's, `Cmd` on macOS).
const PLACEHOLDER: &str = "type a message and press Enter to post it";
/// `as_person`: what the connection's hello said of whether the daemon posts under the person's own Slack token (an older
/// daemon's post goes out as the app, and the hint says so); `None`, with no hello read (a link down, one not up yet), the
/// hint says nothing of the daemon. `explain`: no post from this window's computer has been proved made yet; once one has,
/// the explanation is gone, but the warning for an older daemon stays, since it is not an explanation.
fn hint(as_person: Option<bool>, host: &str, explain: bool) -> Option<String> {
    let chord = if cfg!(target_os = "macos") { "Cmd+Shift+k" } else { "Ctrl+Shift+k" };
    let how = match as_person {
        Some(true) => "What you post appears in the channel as your own message, from your Slack account. ",
        Some(false) => return Some(format!("Ship of Tools on {} is too old to post as you, so what you post appears in the channel as a message from your Slack app, with your chat name. Update it to post as yourself. {chord} changes this project's channel.", computer(host))),
        None => "",
    };
    explain.then(|| format!("{how}{chord} changes this project's channel."))
}

/// The one row the foot shows while it asks for the name.
const ASK: &str = "Your name for chat posts (saved in settings.toml): ";

impl ComposeText {
    pub(super) fn of(draft: Option<&str>, to: Option<String>, focused: bool, as_person: Option<bool>, host: &str, explain: bool) -> Self {
        let text = draft.unwrap_or("");
        if text.is_empty() && to.is_none() {
            return ComposeText::Hint { focused, as_person, host: host.to_string(), explain, kept: None };
        }
        let mut lines = cell_lines(text);
        if lines.is_empty() || text.ends_with('\n') {
            lines.push(String::new());
        }
        if focused {
            lines.last_mut().expect("a line").push('█');
        }
        ComposeText::Draft { lines, to }
    }

    pub(super) fn asking(name: &str, focused: bool) -> Self {
        ComposeText::Name(format!("{name}{}", if focused { "█" } else { "" }))
    }
}

/// The compose rows for a drawer `width` cells wide and `height` rows tall: `> ` and the draft's last three rows, each
/// line wrapped to the width, then one row for its destination (when the title does not say it) with how many rows are
/// not shown. That row is there only when it has something to say: a draft of three rows or fewer for the title's own
/// channel has none. A drawer too short for three keeps one row fewer than its height whenever the row is needed, so the
/// last row dropped is that row's room and the count is true at every height.
pub(in crate::ui) fn compose_rows(text: &ComposeText, width: usize, height: usize) -> Vec<String> {
    let (lines, to) = match text {
        ComposeText::Draft { lines, to } => (lines, to),
        ComposeText::Hint { focused, as_person, host, explain, kept } => {
            let inner = width.saturating_sub(2).max(1);
            let first = format!("{}{PLACEHOLDER}", if *focused { "█" } else { "" });
            let rows = wrap_status(&first, inner, inner).into_iter().enumerate().map(|(i, l)| format!("{}{l}", if i == 0 { "> " } else { "  " }));
            let notes: Vec<String> = hint(*as_person, host, *explain).into_iter().chain(kept.map(str::to_string)).collect();
            return rows.chain(notes.iter().flat_map(|h| wrap_status(h, width, width))).take(height).collect();
        }
        ComposeText::Name(name) => {
            // The prompt and the end of the name, so the cursor stays in view.
            let name: Vec<char> = name.chars().collect();
            let room = width.saturating_sub(ASK.chars().count()).max(1);
            let tail: String = name[name.len().saturating_sub(room)..].iter().collect();
            return Some(format!("{ASK}{tail}")).into_iter().take(height).collect();
        }
    };
    let inner = width.saturating_sub(2).max(1);
    let wrapped: Vec<String> = lines.iter().flat_map(|l| wrap_status(l, inner, inner)).collect();
    // The row is there for a destination, or for the count of rows the draft cannot show.
    let need_row = to.is_some() || wrapped.len() > DRAFT_ROWS.min(height);
    let hidden = wrapped.len().saturating_sub(DRAFT_ROWS.min(height.saturating_sub(usize::from(need_row))));
    let mut out: Vec<String> = wrapped[hidden..].iter().enumerate().map(|(i, l)| format!("{}{l}", if i == 0 { "> " } else { "  " })).collect();
    let count = match hidden {
        0 => None,
        1 => Some("1 line not shown".to_string()),
        n => Some(format!("{n} lines not shown")),
    };
    match (to, count) {
        (None, None) => {}
        (Some(to), None) => out.push(to.clone()),
        (None, Some(count)) => out.push(count),
        (Some(to), Some(count)) => out.push(format!("{to} · {count}")),
    }
    out.split_off(out.len().saturating_sub(height))
}
