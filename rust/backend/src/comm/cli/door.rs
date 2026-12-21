//! The shell door's verbs: what `comm/lib/comm-lib-sotd.sh` turns into the functions rows' work-state scripts and the
//! agents' CLIs call by their 0.6.6 names, each answering as the function did (its exit codes, its one-line reasons).

use crate::comm::Env;
use std::io::Read;

use serde_json::Value;

use super::{gate, routable as routable_check, Out};
use crate::comm::identity::derive::{derive as derive_handle, Kind, Mode};
use crate::comm::registry::registry::{command_lock_wait, iso8601_utc_now, read_doc, touch, update, TOUCH_LOCK_WAIT};

fn registry_path(env: &Env) -> std::path::PathBuf {
    crate::comm::home::comm_home(env).unwrap_or_default().join("registry.json")
}

fn usage(o: Out, text: &str) -> Out {
    let mut o = o;
    o.err(format!("usage: sotd comm {text}"));
    o.exit(2)
}

fn stdin_text() -> String {
    let mut s = String::new();
    let _ = std::io::stdin().read_to_string(&mut s);
    s
}

/// `require-agent` (`sot_require_agent`): exit 0 when this process may act as its row's handle; else its one reason on
/// stdout, exit 1 for a second agent inside the session, 2 for an unreadable ancestry or a row it does not run in.
/// Only `--codex-hook` can return 3. That is still a refusal, with its warning already delivered.
pub(crate) fn require_agent(env: &Env, args: &[String]) -> Out {
    agent_answer(env, args, gate(env))
}

fn agent_answer(env: &Env, args: &[String], verdict: Result<(), (i32, String)>) -> Out {
    let mut o = Out::default();
    if let [flag, session] = args {
        if flag == "--codex-hook" {
            match codex_warning(env, session, verdict.is_err()) {
                Ok(false) if verdict.is_err() => return o.exit(3),
                Err(e) => o.err(format!("sotd comm: cannot maintain Codex hook warnings: {e}")),
                _ => {}
            }
        }
    }
    match verdict {
        Ok(()) => o,
        Err((rc, why)) => {
            o.out(why);
            o.exit(rc)
        }
    }
}

/// Only a refusal creates anything. Atomic directory creation chooses the one hook that warns.
/// A successful check forgets its warning. Storage failures leave the original verdict in force.
fn codex_warning(env: &Env, session: &str, refused: bool) -> std::io::Result<bool> {
    use std::{fs, io::ErrorKind};
    let Some(home) = crate::comm::home::comm_home(env) else { return Ok(true) };
    let dir = home.join("hook-warnings");
    if refused {
        fs::create_dir_all(&dir)?;
    }
    let meta = match fs::symlink_metadata(&dir) {
        Err(e) if !refused && e.kind() == ErrorKind::NotFound => return Ok(false),
        result => result?,
    };
    if !warning_directory(&meta) {
        return Err(std::io::Error::other(format!("expected a directory at {}", dir.display())));
    }
    fn key(s: &str, extra: &str, limit: usize) -> String {
        if !s.is_empty() && s.len() <= limit && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c)) {
            s.to_owned()
        } else {
            "unknown".into()
        }
    }
    let row = key(&env.text("SOT_WORKSPACE_ID"), "._-", 128);
    let mark = dir.join(format!("codex-{row}.{}", key(session, "-", 64)));
    if !refused {
        match fs::remove_dir(mark) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => return Ok(false),
        }
    }
    match fs::create_dir(&mark) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists && warning_directory(&fs::symlink_metadata(&mark)?) => return Ok(false),
        result => result?,
    }
    sweep_warnings(&dir, &mark)?;
    Ok(true)
}

// Check the entry itself. A Windows junction can also present as a directory.
fn warning_directory(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    if std::os::windows::fs::MetadataExt::file_attributes(meta) & 0x400 != 0 {
        return false;
    }
    meta.is_dir()
}

/// Keep the new claim and the newest 63 others in the comm home. Never recurse.
/// Another winning hook or a successful check can have removed a mark first.
fn sweep_warnings(dir: &std::path::Path, current: &std::path::Path) -> std::io::Result<()> {
    use std::{fs, io::ErrorKind};
    let mut older = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry.path() == current || !name.starts_with("codex-") || !name.contains('.') {
            continue;
        }
        match entry.metadata() {
            Ok(m) if warning_directory(&m) => older.push((m.modified()?, entry.path())),
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    older.sort_unstable();
    for (_, path) in older.into_iter().rev().skip(63) {
        if let Err(e) = fs::remove_dir(path) {
            if e.kind() != ErrorKind::NotFound {
                return Err(e);
            }
        }
    }
    Ok(())
}

/// `routable <name> <project root>`: exit 0, or its one reason on stdout and exit 1.
pub(crate) fn routable(env: &Env, args: &[String]) -> Out {
    let mut o = Out::default();
    let [name, root] = args else { return usage(o, "routable <name> <project root>") };
    match routable_check(env, name, root, &registry_path(env)) {
        Ok(()) => o,
        Err(why) => {
            o.out(why);
            o.exit(1)
        }
    }
}

/// `registry read [h] | put <h> | del <h> | touch <h> | del-provisional <h> <root> <nonce>`: `read` exits 0 present,
/// 1 absent, 2 unreadable, the JSON on stdout; `put` takes the entry on stdin; `del-provisional` exits 0 deleted, 2 not
/// the spawn's own any more, 1 failed.
/// Every write is one locked step; a failed one prints its FAILED line on stderr and exits 1.
pub(crate) fn registry(env: &Env, args: &[String]) -> Out {
    let mut o = Out::default();
    let path = registry_path(env);
    let failed = |mut o: Out, e: String| {
        o.err(format!("FAILED: {e}"));
        o.exit(1)
    };
    match args {
        [v] if v == "read" => match read_doc(&path) {
            Ok(doc) => {
                o.out(doc.to_string());
                o
            }
            Err(_) => o.exit(2),
        },
        [v, h] if v == "read" => match read_doc(&path) {
            Ok(doc) => match doc["agents"].get(h) {
                Some(e) => {
                    o.out(e.to_string());
                    o
                }
                None => o.exit(1),
            },
            Err(_) => o.exit(2),
        },
        [v, h] if v == "put" => {
            if h.is_empty() {
                o.err("registry_put: refusing to write an empty/blank handle");
                return o.exit(1);
            }
            let Ok(entry) = serde_json::from_str::<Value>(&stdin_text()) else {
                return failed(o, "the entry to write is not JSON, so nothing was written".into());
            };
            match update(env, &path, command_lock_wait(env), |agents| {
                agents.insert(h.clone(), entry);
                Ok(((), true))
            }) {
                Ok(()) => o,
                Err(e) => failed(o, e),
            }
        }
        [v, h] if v == "del" => match update(env, &path, command_lock_wait(env), |agents| Ok(((), agents.remove(h).is_some()))) {
            Ok(()) => o,
            Err(e) => failed(o, e),
        },
        [v, h] if v == "touch" => match touch(env, &path, h) {
            Ok(()) => o,
            Err(e) => failed(o, e),
        },
        [v, h, root, nonce] if v == "del-provisional" => {
            if h.is_empty() || nonce.is_empty() {
                return o.exit(2);
            }
            let deleted = update(env, &path, command_lock_wait(env), |agents| {
                let ours = agents.get(h).is_some_and(|e| {
                    let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
                    s("status") == "spawning" && s("root") == root && s("nonce") == nonce
                });
                if ours {
                    agents.remove(h);
                }
                Ok((ours, ours))
            });
            match deleted {
                Ok(true) => o,
                Ok(false) => o.exit(2),
                Err(e) => failed(o, e),
            }
        }
        _ => usage(o, "registry <read [h]|put <h>|del <h>|touch <h>|del-provisional <h> <root> <nonce>>"),
    }
}

/// `derive <reclaim|fresh> <root> <raw host> [--agent claude|codex] [--claim]`: three lines, the handle, its qualifier
/// and tier 1's name; the derivation's lines on stderr; exit 1 with nothing written when no tier can be taken. With
/// `--claim`, the entry on stdin is written in the same locked step. `--agent` is the kind the handle is derived for
/// (Claude when omitted); it is the spawn's option, for an unnamed Codex child, and a join derives in its own process.
/// Any other argument, a repeat or another order is usage (2).
pub(crate) fn derive(env: &Env, args: &[String]) -> Out {
    derive_from(env, args, stdin_text)
}

/// `derive`, with the claim's entry read through `entry_text` (a test's stand-in for stdin).
fn derive_from(env: &Env, args: &[String], entry_text: impl FnOnce() -> String) -> Out {
    const USAGE: &str = "derive <reclaim|fresh> <root> <raw host> [--agent claude|codex] [--claim]";
    let mut o = Out::default();
    let [mode, root, host, options @ ..] = args else { return usage(o, USAGE) };
    let (kind, rest) = match options {
        [flag, k, rest @ ..] if flag == "--agent" && matches!(k.as_str(), "claude" | "codex") => (Kind::of(k), rest),
        _ => (Kind::Claude, options),
    };
    let claim = match rest {
        [] => false,
        [flag] if flag == "--claim" => true,
        _ => return usage(o, USAGE),
    };
    let mode = match mode.as_str() {
        "reclaim" => Mode::Reclaim,
        "fresh" => Mode::Fresh,
        other => {
            o.err(format!("sot_derive_handle: invalid mode '{other}' (want reclaim or fresh)"));
            return o.exit(1);
        }
    };
    let entry = if claim {
        match serde_json::from_str::<Value>(&entry_text()) {
            Ok(e) => Some(e),
            Err(_) => {
                o.err("claim_derived_handle: the entry to write is not JSON; nothing was written");
                return o.exit(1);
            }
        }
    } else {
        None
    };
    let mut notes = Vec::new();
    let unreadable = "comm: the registry could not be read, so no handle was derived; nothing was written".to_string();
    let got = if let Some(entry) = entry {
        update(env, &registry_path(env), command_lock_wait(env), |agents| {
            let d = derive_handle(mode, root, host, kind, agents, None, &mut notes)?;
            agents.insert(d.name.clone(), entry);
            Ok((d, true))
        })
        .map_err(|e| if e.starts_with("the registry could not be read") { unreadable.clone() } else { e })
    } else {
        read_doc(&registry_path(env))
            .map_err(|_| unreadable.clone())
            .and_then(|doc| derive_handle(mode, root, host, kind, &doc["agents"].as_object().cloned().unwrap_or_default(), None, &mut notes))
    };
    o.errs(&notes);
    match got {
        Ok(d) => {
            o.out(&d.name);
            o.out(&d.qualifier);
            o.out(&d.tier1);
            o
        }
        Err(e) => {
            o.err(e);
            o.exit(1)
        }
    }
}

/// `self-slot <host> <workspace id>`: the unpinned self file's leaf, or its reason and exit 1.
pub(crate) fn self_slot(_env: &Env, args: &[String]) -> Out {
    let mut o = Out::default();
    let (host, ws) = match args {
        [h] => (h.as_str(), ""),
        [h, w] => (h.as_str(), w.as_str()),
        _ => return usage(o, "self-slot <host> [workspace id]"),
    };
    match crate::comm::identity::self_file::slot_leaf(host, ws) {
        Ok(leaf) => {
            o.stdout = leaf;
            o
        }
        Err(e) => {
            o.err(e);
            o.exit(1)
        }
    }
}

/// `slug <label>`: the row slug a label gives, for the spawn's same-label refusal.
pub(crate) fn slug(_env: &Env, args: &[String]) -> Out {
    let mut o = Out::default();
    match args {
        [label] => o.out(sot_topology::endpoint::slug(label)),
        _ => return usage(o, "slug <label>"),
    }
    o
}

/// `handoff-line <h>`: the line naming the session's recovery file, when it exists.
pub(crate) fn handoff_line(_env: &Env, args: &[String]) -> Out {
    let mut o = Out::default();
    if let [h] = args {
        if let Some(line) = super::start::handoff_line(h, &std::env::current_dir().unwrap_or_default()) {
            o.out(line);
        }
    }
    o
}

/// `ensure-home`: the comm folder made whole, as the first command of a session makes it.
pub(crate) fn ensure_home(env: &Env, _args: &[String]) -> Out {
    let mut o = Out::default();
    match crate::comm::home::comm_home(env) {
        Some(h) => {
            o.errs(&crate::comm::home::ensure(&h, env));
            o
        }
        None => {
            o.err("ensure_home: no comm folder: none of SOT_COMM_HOME, HOME or USERPROFILE is set");
            o.exit(1)
        }
    }
}

/// `stop-mark <h>`: the Stop hook's mark, `stop_at`, which holds the wake off the row while its hook runs (rows'
/// `stop` deletes it). One try within a second; silent, as a missed mark only lets the wake look.
pub(crate) fn stop_mark(env: &Env, args: &[String]) -> Out {
    let o = Out::default();
    let [h] = args else { return usage(o, "stop-mark <handle>") };
    let turn = crate::rows::work_state::codex_turn(&env.text("SOT_CODEX_TURN"));
    let marked = update(env, &registry_path(env), TOUCH_LOCK_WAIT, |agents| {
        let Some(e) = agents.get_mut(h).and_then(Value::as_object_mut) else { return Ok((0, false)) };
        if crate::rows::work_state::older_turn(e, turn.as_ref()) {
            return Ok((3, false));
        }
        e.insert("stop_at".into(), iso8601_utc_now().into());
        Ok((0, true))
    });
    o.exit(marked.unwrap_or(1))
}

#[cfg(test)]
#[path = "door_tests.rs"]
mod tests;
