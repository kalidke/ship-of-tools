//! The wake's refusal reasons in a person's words: the one table `sotd status` reads for a session whose unread mail no
//! wake was typed for in two minutes (`mod.rs`, [`super::WITHHELD_AFTER`]). Every reason the wake can return has an entry;
//! `reasons_tests.rs` reads the wake's own sources for them, so a new or renamed reason cannot pass unsaid.

/// `(reason, what is the matter, what to do)`; the reasons are those `screen.rs`, `attempt.rs` and `mod.rs` return.
pub(crate) const REASONS: &[(&str, &str, &str)] = &[
    ("input not empty", "text is waiting unsent in its input box", "Send or clear it."),
    ("cursor not at the prompt", "text is waiting unsent in its input box", "Send or clear it."),
    ("not in an input box", "a dialog or a menu is open in it, or text of more than one row is waiting unsent in its input box", "Look at the session: answer the dialog, or send or clear the text."),
    ("no cursor", "its screen shows no cursor", "Look at the session."),
    ("no prompt glyph", "its screen shows no prompt", "Look at the session."),
    ("text before the glyph", "its screen shows text before the prompt", "Look at the session."),
    ("no wake predicate for this agent", "the daemon cannot read this agent's prompt", "Look at the session."),
    ("agents panel focused or unrecognised", "its agents panel has the focus", "Look at the session and move the focus back to the prompt."),
    ("the panel's dot is not on main", "its agents view is on another agent", "Look at the session and select main."),
    ("typed text not in main's input box", "the wake line the daemon typed does not show alone in its input box", "Look at the session."),
    ("stop hook running", "its end-of-turn hook is running or never ended", "Wait a minute, then look at the session."),
    ("the typed wake line has not shown", "the wake line the daemon typed does not show in its input box", "Look at the session."),
    ("text not confirmed", "the daemon could not confirm that its wake line was typed", "Look at the session."),
    ("another typing on this row", "another program is typing into it", "Wait a minute, then look at the session."),
    ("prompt not free", "its screen is not a free prompt", "Look at the session."),
    ("the empty write that takes the pen failed", "the daemon could not take the session's input", "Look at the session."),
    ("moved during the hold", "its screen kept changing while the daemon watched it", "Look at the session."),
];

/// What is the matter and what to do for `reason`, as `sotd status` says them. A reason this build does not know (a newer
/// daemon's) is said as it came, with `Look at the session.`
pub(crate) fn words(reason: &str) -> (String, String) {
    match REASONS.iter().find(|(r, _, _)| *r == reason) {
        Some((_, what, todo)) => (what.to_string(), todo.to_string()),
        None => (format!("the wake was refused ({})", reason.replace(char::is_control, " ")), "Look at the session.".to_string()),
    }
}

#[cfg(test)]
#[path = "reasons_tests.rs"]
mod tests;
