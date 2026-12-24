// conversation.rs — the conversation a row's agent is in, as the session's own hook last named it in the row's state
// folder. Rows' watchdog resumes it when the agent was killed or crashed.

use std::path::Path;

/// The longest binding file read: an id, its newline, and room to see that there is more.
const BINDING_MAX: u64 = 64;

/// The file in the row's state folder that names the conversation, by agent kind. Claude's is written by the prompt hook
/// (`comm/work_state/hooks/comm-status-working.sh`), beside the file `SOT_SELECTION_FILE` names. `None` for an agent that
/// has no conversation.
pub(crate) fn file(agent_kind: &str) -> Option<&'static str> {
    match agent_kind {
        "claude" => Some("claude-session"),
        "codex" => Some(super::env::CODEX_THREAD_FILE),
        _ => None,
    }
}

/// The conversation the row's agent last named. `None` for an agent that has none, for no file (no hook has run) and for
/// a file that holds no id.
pub(crate) fn named(state_dir: &Path, agent_kind: &str) -> Option<String> {
    let text = sot_platform::host::read_regular(&state_dir.join(file(agent_kind)?), BINDING_MAX).ok()?;
    let id = text.trim_end();
    crate::rows::reauth::is_session_id(id).then(|| id.to_string())
}

#[cfg(test)]
#[path = "conversation_tests.rs"]
mod tests;
