//! `sotd comm session-start` (comm-session-start.sh): the receive bootstrap. Resolve the identity, join, print one
//! `BOOTSTRAP-ARM` line and the start lines, and stop: the daemon wakes the row, so there is nothing to arm. With
//! `--again` (the SessionStart hook after a clear or a compaction) it joins nothing and writes nothing: the process
//! lives on and the row stays joined, so the session is told its handle and handoff, and the join, which
//! rewrites the registry entry, never wipes the row's work-state.

use crate::comm::Env;
use crate::comm::registry::registry::command_lock_wait;
use super::{context_with, gate, join, unroutable, Out, Unroutable};

/// A full start's wait for each registry lock take of its join, or `SOT_LOCK_WAIT_SECS` when that is longer: in a
/// computer's boot, holders slowed by every row starting at once kept the lock 18 to 28 s, past a join's own 10 s, and
/// the starts that gave up left their sessions with no handle. For a row's session the waits of the whole start total 105 s
/// (two takes of 40 s, `comm-status.sh join`'s 15 s, `agent.join`'s 10 s), inside the two minutes an agent's shell call
/// is given.
pub(crate) const START_LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(40);

/// The wait of each registry lock take of a full start: `START_LOCK_WAIT`, or the lock-wait variable's when longer.
fn start_wait(env: &Env) -> std::time::Duration {
    command_lock_wait(env).max(START_LOCK_WAIT)
}

/// The work-state rule, printed on every start: the row's color is read from it.
const WORKSTATE_RULE: &str = "Work-state (nav row colour) \u{2014} stamp it yourself with comm-status.sh <working|waiting|blocked|done|idle> \"why\":
  Priority: the white result badge above all, then red, then GREEN, then purple, then blue/gray.
  Red and green outrank purple STRUCTURALLY. While your turn is running the row is GREEN, even if a job you launched is also running \u{2014} purple is a BETWEEN-turns colour, for when nothing of yours is running but something you launched is still outstanding. Red is a decision that parks the work, shown once your turn has ENDED; one raised mid-turn shows green until the turn stops, which is correct: you are still working.
  Stamp waiting (purple) the moment you delegate; it is sticky across turns until you stamp working/idle/done when the job lands.
  A background job does NOT make you idle. Blocked (red, a card in your person's Queue) is for a decision that parks the work. The kinds: a merge, a tag, a release, money, public text, a choice only your person's preference settles. The test for parking: if you could go on with what was asked by taking the choice you would recommend and saying so, it is not a card; say what you chose, or ask in the reply. Raise a card by ending the turn with a closing block that opens with the full SITREP-QUESTION line below, the context to answer it cold and the jobs below it, whenever the decision arises, never with a plain SITREP:. A question that clarifies what your person meant, or offers a next step that is none of those kinds, is the reply: no marker, no stamp. A card: two designs are built and your person must pick which one lands. A reply: which of two files they meant, or whether to go on to the next item. A prompt your person types leaves your open question standing, so when they type the answer instead of using the card, close that turn with a marker line or stamp a state, or the card stays. If what they typed was a side question and the turn closes with a marker line, close with the same question line again, since any other marker line ends the question. Waiting is for a job or a peer you await when no decision is owed. Full mechanics: the sot-comm skill's references/work-state.md.
Turn end: when a turn CLOSES an effort (a result landed, a fix shipped, a diagnosis reached) or ends parked, its last block opens with a marker line \u{2014} SITREP: <headline> (done) / SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path> (blocked) / SITREP-WAITING: <what for> (waiting) \u{2014} all on one line, followed by the context needed to answer cold or the sitrep chain in plain words (the sitrep skill: no hashes, paths, names, backticks or bullets in the prose). Options: with at least two (letter) choices and Recommend with a letter are required. Use Irreversible: for a merge, a tag, a General registration or anything else that cannot be undone, saying what it does (the card requires acknowledgment before its answer buttons work, and the click types the answer into the pane). A question carries a decision page (Page:, made with /decision-page) by default: skip it only when the question and a sentence or two of background are everything the person needs to decide. An Irreversible: question always carries one, and a stamp of one without a page is refused, except on a turn your person typed that ends with a reply they can read, where the line stamps as written. Page: belongs to the question alone: a result or a report goes into the repo's project log (with none, name its path in your closing words), and a Page: on any other line offers nothing. The Stop hook stamps the row from that line; on a turn a machine started, an incomplete question gets one nudge before stamping, and a stop-hook continuation passes and stamps its marker. A step in a live back-and-forth owes no closing report: answer and end; a decision of the kinds above still ends the turn with the question line. A turn your person typed that ends with a reply they can read is sent back only for unread mail, and its marker line stamps as written, so write the line right the first time: the Stop hook's other nudges are for a turn a machine started and for a typed turn that ends with no reply.";

/// The order that every Julia run goes through the row's REPL, with the four cases that need a fresh process, printed only
/// in a row, since a session outside any row has no REPL. An order and not an offer: a mild sentence in this place was not
/// kept. The `julia-repl` skill opens with the same rule and the same four cases.
const JULIA: &str = "Julia: this workspace has a persistent Julia REPL. Packages stay loaded in it between calls, so nobody waits for them again. Its commands are sot-fe repl eval \"$SOT_WORKSPACE_ID\" --code '<code>' and sot-fe repl run \"$SOT_WORKSPACE_ID\" <file.jl>; both return the output. House rule: every Julia run in this workspace goes through it. Do not start julia yourself. This holds for the whole session, for one-line checks and test runs too, and also after an error. There are four exceptions, and in each a fresh julia process is required: code that defines a stand-in for real code, such as a stub module or a replaced package function (the REPL is shared, and the stand-in would hide the real code from everyone after you); a measurement of what someone waits for when starting Julia; code of another checkout or project than this workspace's folder (the REPL would load this folder's copy); and parallel or long jobs (the REPL runs one thing at a time). If it answers outcome: busy, nothing ran: someone else is using it, or a run of yours that timed out is still going. Wait a little and ask again. If it has exited, the next call starts it. After you edit a package's source, repl run with --fresh loads the new version: it restarts the REPL and empties Main, which your person shares, and the file's output goes to their drawer, not to you, so read a result with a call after it. Read the julia-repl skill before the first call.";

/// Where a row's session runs and what its person has, printed only in a row (`SOT_WORKSPACE_ID`): a session once went
/// looking for another session to ask, from inside the window it was already in.
const IN_A_ROW: &str = "In a row: you run in a row of this computer's Ship of Tools window, and your person watches your pane there; sot-fe drives that window (goto, docs, preview, type, screen). For anything your person must type themselves (a password, an interactive login), give them a terminal-only row with no agent: comm-spawn.sh <a folder no row holds, such as your home folder> --agent none, then sot-fe goto <the workspace id it prints> (the sot-comm skill, A terminal for your person). A person makes the same row with Shift+Enter in the new-session picker.";

/// The session's recovery file, `<project root>/dev/output/handoff-<handle>.md`, as one line when it exists.
pub(crate) fn handoff_line(handle: &str, cwd: &std::path::Path) -> Option<String> {
    if handle.is_empty() {
        return None;
    }
    let root = crate::comm::identity::paths::raw_root(cwd);
    let file = format!("{root}/dev/output/handoff-{handle}.md");
    std::path::Path::new(&file)
        .is_file()
        .then(|| format!("HANDOFF: read {file} before other work; it is this session's recovery file."))
}

/// A Windows Codex row joins from its first prompt. A session transition only reads the pinned identity.
pub(super) fn windows_codex(env: &Env) -> bool {
    cfg!(windows) && env.text("SOT_AGENT_KIND") == "codex" && env.get_nonempty("SOT_WORKSPACE_ID").is_some()
}

pub(crate) fn session_start(env: &Env, args: &[String]) -> Out {
    let mut o = Out::default();
    let again = args == ["--again"];
    if !args.is_empty() && !again {
        o.err("usage: comm-session-start.sh [--again]");
        return o.exit(2);
    }
    let fail = |mut o: Out| {
        o.out("BOOTSTRAP-ARM handle=none identity=FAIL WAKE: n/a");
        o
    };
    if let Err((_, why)) = gate(env) {
        o.err(format!("comm-session-start: {why}"));
        return fail(o);
    }
    let mut notes = Vec::new();
    let manual = windows_codex(env);
    let ctx = match context_with(env, manual && !again, !again, &mut notes) {
        Ok(c) => c,
        Err(e) => {
            o.errs(&notes);
            o.err(e);
            return fail(o);
        }
    };
    o.errs(&notes);
    if manual && (ctx.row_id != ctx.workspace_id || env.get_nonempty("SOT_COMM_SELF_FILE").is_none()
        || !env.text("SOT_SOCKET").starts_with(r"\\.\pipe\"))
    {
        o.err("REFUSED: this Codex row lacks its own pinned identity slot or daemon pipe.");
        return fail(o);
    }
    // A daemon-pinned self file that does not exist yet: this row never joined, so it has no identity to keep.
    let cold = env.get_nonempty("SOT_COMM_SELF_FILE").is_some_and(|f| !std::path::Path::new(f).is_file());
    if !ctx.name_held_by.is_empty() && !ctx.row_id.is_empty() {
        let held = crate::comm::identity::self_file::read(&ctx.self_file).map(|f| f.name).unwrap_or_default();
        o.out(format!("comm-session-start: @{held} moved to row {}; this row ({}) joins it again", ctx.name_held_by, ctx.row_id));
    }
    // The slot already names another project's identity (the context discarded it): refuse.
    if !cold && ctx.name.is_empty() && ctx.name_held_by.is_empty() && ctx.self_file.is_file() {
        o.out("BOOTSTRAP-ARM handle=none identity=FAIL WAKE: n/a");
        o.err(format!(
            "REFUSED: {} already names a different, validated identity (see the diagnostic line above) \u{2014} refusing to join over it. A row's self file is its own; a session outside any row that shares a slot is started with a private SOT_COMM_SELF_FILE of its own; nothing started inside a session joins. See this skill's Identity line and references/reclaim-handle.md.",
            ctx.self_file.display()
        ));
        return o;
    }
    if again {
        return start_again(env, o, &ctx);
    }
    let joined = if manual {
        join::manual_start(env, &ctx, start_wait(env))
    } else {
        join::join_within(env, &[], start_wait(env))
    };
    let mut text = joined.stderr.clone();
    text.push_str(&joined.stdout);
    o.stdout.push_str(&text);
    if manual && joined.code == join::MISMATCH {
        o.out("BOOTSTRAP-ARM handle=none identity=MISMATCH WAKE: n/a");
        return o;
    }
    let handle = joined
        .stdout
        .lines()
        .find_map(|l| l.strip_prefix("Joined sot-comm as @"))
        .and_then(|r| r.split_whitespace().next())
        .unwrap_or("")
        .to_string();
    if handle.is_empty() {
        return fail(o);
    }
    if manual {
        o.out(format!("BOOTSTRAP-ARM handle={handle} identity=ok WAKE: daemon"));
    } else {
        let identity = if text.contains("still being heartbeated") { "MISMATCH" } else { "ok" };
        o.out(format!("BOOTSTRAP-ARM handle={handle} identity={identity} WAKE: daemon"));
    }
    start_lines(env, &ctx, &handle, &mut o);
    o
}

/// The lines both forms print after their own header: the handoff, the open question, the work-state rule and,
/// in a row, the Julia order and the row note.
fn start_lines(env: &Env, ctx: &crate::comm::identity::context::Context, handle: &str, o: &mut Out) {
    if let Some(line) = handoff_line(handle, &std::env::current_dir().unwrap_or_default()) {
        o.out(line);
    }
    if let Some(line) = open_question_line(ctx, handle) {
        o.out(line);
    }
    o.out(WORKSTATE_RULE);
    if windows_codex(env) {
        o.out("These hooks require Windows PowerShell 5.1. Check /hooks if Codex selects another shell. Use the sot-comm skill for every script. Check mail on a Stop request or a queued wake. Use only skills listed for this session.");
        return;
    }
    if let Some(line) = row_note(env) {
        o.out(JULIA);
        o.out(line);
    }
}

/// `--again`: the start lines for a session whose context was cleared or compacted, from the identity as it resolves;
/// nothing is joined or written. An identity a send would refuse is a failure with one sentence, naming the way back
/// where a join helps.
fn start_again(env: &Env, mut o: Out, ctx: &crate::comm::identity::context::Context) -> Out {
    let handle = ctx.name.as_str();
    let why = unroutable(handle, &ctx.project_root, &ctx.registry()).map(|cause| match cause {
        Unroutable::NoIdentity => "comm-session-start: this session has no sot-comm identity; run /sot-session-start to join".to_string(),
        Unroutable::Absent => format!("comm-session-start: @{handle} has no registry entry for this project; run /sot-session-start to join"),
        Unroutable::OtherRoot(_) => format!("comm-session-start: @{handle} is registered to a different project; run /sot-session-start to join"),
        // A registry with no file at its path (the reader's NotFound) is joined afresh by the full start; one that is there and unreadable it refuses too,
        // and a join would rewrite its entry whole, so that one gets no instruction.
        Unroutable::Unreadable if matches!(std::fs::symlink_metadata(ctx.registry()), Err(e) if e.kind() == std::io::ErrorKind::NotFound) => {
            format!("comm-session-start: the registry is missing, so @{handle} is unverified; run /sot-session-start to join")
        }
        Unroutable::Unreadable => format!("comm-session-start: the registry could not be read, so @{handle} is unverified; the next start reads it again"),
    });
    if let Some(why) = why {
        o.out("BOOTSTRAP-ARM handle=none identity=FAIL WAKE: n/a");
        o.out(why);
        return o;
    }
    o.out(format!("BOOTSTRAP-ARM handle={handle} identity=ok WAKE: daemon"));
    o.out(format!("Your context was cleared or compacted; you are still joined as @{handle}, and nothing was re-joined. Read mail with comm-poll.sh, send with comm-send.sh."));
    start_lines(env, ctx, handle, &mut o);
    o
}

/// The question the row's last session left open, which the join kept (rows' work-state: it reads red until answered).
fn open_question_line(ctx: &crate::comm::identity::context::Context, handle: &str) -> Option<String> {
    let doc = crate::comm::registry::registry::read_doc(&ctx.registry()).ok()?;
    let q = doc["agents"][handle]["question"].as_str().filter(|q| !q.is_empty())?;
    Some(format!("OPEN QUESTION (kept from this row's last session; at this start it is already stamped and red in your person's Queue, so do not stamp it again): {q} Your person's answer through the card or its decision page ends it. A prompt your person types leaves it standing, so when they type the answer instead of using the card, close that turn with a marker line or stamp a state, or the card stays. If what they typed was a side question and the turn closes with a marker line, close with the same question line again, since any other marker line ends the question. A stamp of working, idle or done also withdraws it, so stamp one only once it is answered or moot."))
}

/// `IN_A_ROW` for a session the daemon started in a row (its leg carries `SOT_WORKSPACE_ID`), else nothing.
fn row_note(env: &Env) -> Option<&'static str> {
    env.get_nonempty("SOT_WORKSPACE_ID").map(|_| IN_A_ROW)
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
