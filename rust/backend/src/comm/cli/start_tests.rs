use super::*;
use crate::comm::test_home::TestHome;

#[test]
fn a_session_start_joins_and_prints_one_bootstrap_line_and_the_rules() {
    let t = TestHome::new();
    let o = session_start(&t.env, &[]);
    let h = crate::comm::identity::derive::tier(1, &t.root(), "box1", Default::default()).1;
    assert_eq!(o.code, 0);
    assert!(o.stdout.contains(&format!("Joined sot-comm as @{h} ")), "{}", o.stdout);
    assert!(o.stdout.contains(&format!("\nBOOTSTRAP-ARM handle={h} identity=ok WAKE: daemon\n")), "{}", o.stdout);
    assert!(o.stdout.contains("Work-state (nav row colour)"), "{}", o.stdout);
    assert!(o.stdout.contains("Others in this computer's registry: ") && o.stdout.contains("still reaches them through the hub"), "{}", o.stdout);
    assert!(o.stdout.lines().any(|line| line.contains("SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>")), "{}", o.stdout);
    assert!(!o.stdout.contains("In a row:"), "a session outside any row is told nothing about a window: {}", o.stdout);
    assert_eq!(session_start(&t.env, &["x".into()]).code, 2);
}

/// The rule every session is printed: red is a decision that parks the work, the kinds, the test for parking, the two
/// examples and what a typed prompt does; and no longer that any item needing the person ends the turn blocked.
#[test]
fn the_work_state_rule_says_what_makes_a_card_and_what_a_typed_prompt_does() {
    let t = TestHome::new();
    let o = session_start(&t.env, &[]);
    assert!(!o.stdout.contains("If ANY item needs the user"), "{}", o.stdout);
    assert!(!o.stdout.contains("Red is a question that needs the user"), "{}", o.stdout);
    assert!(o.stdout.contains("Red is a decision that parks the work, shown once your turn has ENDED"), "{}", o.stdout);
    assert!(o.stdout.contains("Blocked (red, a card in your person's Queue) is for a decision that parks the work."), "{}", o.stdout);
    assert!(o.stdout.contains(KINDS), "{}", o.stdout);
    assert!(o.stdout.contains("if you could go on with what was asked by taking the choice you would recommend and saying so, it is not a card"), "{}", o.stdout);
    assert!(o.stdout.contains("Raise a card by ending the turn with a closing block that opens with the full SITREP-QUESTION line below, the context to answer it cold and the jobs below it, whenever the decision arises, never with a plain SITREP:"), "{}", o.stdout);
    assert!(o.stdout.contains("A card: two designs are built") && o.stdout.contains("A reply: which of two files they meant"), "{}", o.stdout);
    assert!(o.stdout.contains("offers a next step that is none of those kinds, is the reply: no marker, no stamp"), "{}", o.stdout);
    assert!(
        o.stdout.contains("A prompt your person types leaves your open question standing, so when they type the answer instead of using the card, close that turn with a marker line or stamp a state, or the card stays. If what they typed was a side question and the turn closes with a marker line, close with the same question line again, since any other marker line ends the question."),
        "{}", o.stdout
    );
}

/// The kinds sentence, word for word: the start rule, the work-state reference and the root `AGENTS.md` hold the rule's
/// full text, and the status-floor suite compares them (`case_the_kinds_sentence_is_the_same_in_the_three_full_statements`).
const KINDS: &str = "The kinds: a merge, a tag, a release, money, public text, a choice only your person's preference settles.";

/// A full start waits for a live holder of the registry lock past a join's own bound: in a computer's boot holders kept
/// it 18 to 28 s, and a start that gave up at 10 s left its session with no handle
/// (SESSION-START-FAILS-ON-A-HELD-REGISTRY-LOCK).
#[cfg(unix)]
#[test]
fn a_session_start_waits_for_a_live_holder_past_a_joins_bound() {
    struct Holder(std::process::Child);
    impl Drop for Holder {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut t = TestHome::exclusive();
    t.set("SOT_LOCK_WAIT_SECS", "1");
    let lock = t.home.join(".registry.lock");
    let holder = Holder(std::process::Command::new("sleep").arg("30").spawn().expect("a holder process"));
    std::fs::write(&lock, format!("{}\n", crate::comm::registry::lock::record_for(&t.env, holder.0.id()))).unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        std::fs::remove_file(&lock).unwrap();
    });
    let o = session_start(&t.env, &[]);
    release.join().unwrap();
    drop(holder);
    assert!(o.stdout.contains(" identity=ok "), "{}", o.stdout);
}

/// A full start's wait is 40 s, or the variable's when longer: a value under 40 does not shorten it.
#[test]
fn a_session_starts_wait_is_forty_seconds_or_the_variable_when_longer() {
    let mut t = TestHome::exclusive();
    let secs = std::time::Duration::from_secs;
    assert_eq!(start_wait(&t.env), secs(40));
    t.set("SOT_LOCK_WAIT_SECS", "90");
    assert_eq!(start_wait(&t.env), secs(90));
    t.set("SOT_LOCK_WAIT_SECS", "1");
    assert_eq!(start_wait(&t.env), secs(40));
}

/// A row's session is told it is in the window, and how its person gets a terminal of their own.
#[test]
fn a_rows_session_start_says_it_is_in_the_window_and_how_to_give_its_person_a_terminal() {
    let mut t = TestHome::new();
    assert_eq!(row_note(&t.env), None);
    t.set("SOT_WORKSPACE_ID", "ws-1");
    let line = row_note(&t.env).expect("a row's leg carries its workspace id");
    assert!(line.starts_with("In a row:"), "{line}");
    assert!(line.contains("comm-spawn.sh <a folder no row holds") && line.contains("--agent none") && line.contains("sot-fe goto"), "{line}");
    assert!(line.contains("Shift+Enter"), "{line}");
}

/// A row's session is ordered to run its Julia in the row's REPL, with the four cases that need a fresh process, by both
/// forms of the start; a session outside any row has no REPL and reads nothing of one.
#[test]
fn a_rows_session_start_orders_julia_into_the_repl_and_one_outside_a_row_names_no_repl() {
    let mut t = TestHome::new();
    // A pinned slot that names no row: this process has no capsule above it, so it may not act as a row.
    let pinned = t.home.join("self").join("mine.txt");
    t.set("SOT_COMM_SELF_FILE", &pinned);
    let both = |t: &TestHome| [session_start(&t.env, &[]).stdout, session_start(&t.env, &["--again".into()]).stdout];
    for out in both(&t) {
        assert!(out.contains(" identity=ok ") && out.contains("Work-state (nav row colour)"), "{out}");
        assert!(!out.contains("REPL") && !out.contains("every Julia run") && !out.contains("start julia"), "{out}");
    }
    t.set("SOT_WORKSPACE_ID", "ws-1");
    for out in both(&t) {
        for phrase in [
            "every Julia run in this workspace goes through it. Do not start julia yourself.",
            "for one-line checks and test runs too, and also after an error",
            "four exceptions, and in each a fresh julia process is required",
            "a stand-in for real code",
            "a measurement of what someone waits for when starting Julia",
            "another checkout or project than this workspace's folder",
            "parallel or long jobs",
        ] {
            assert!(out.contains(phrase), "{phrase:?} is not in: {out}");
        }
    }
}

/// A slot that names another project's identity is never joined over without a pin.
#[test]
fn a_session_start_refuses_a_slot_another_project_holds() {
    let mut t = TestHome::new();
    // The shared slot is last-writer-wins; a private one is a session's own.
    let private = t.home.join("self").join("mine.txt");
    crate::comm::identity::self_file::write(&private, "other-box1", "other", "/other").unwrap();
    t.set("SOT_COMM_SELF_FILE", &private);
    let o = session_start(&t.env, &[]);
    assert!(o.stdout.starts_with("BOOTSTRAP-ARM handle=none identity=FAIL"), "{}", o.stdout);
    assert!(o.stderr.contains("REFUSED:"), "{}", o.stderr);
}

/// What a session is told of a question the row kept: that it is already stamped and red in the Queue, that it stamps
/// nothing again, that the answer through the card ends it, and that a prompt typed instead leaves it standing.
fn assert_kept_question_words(line: &str) {
    assert!(line.contains("at this start it is already stamped and red in your person's Queue, so do not stamp it again"), "{line}");
    assert!(line.contains("): which one? Your person's answer through the card or its decision page ends it."), "{line}");
    assert!(line.contains("A prompt your person types leaves it standing, so when they type the answer instead of using the card, close that turn with a marker line or stamp a state, or the card stays. If what they typed was a side question and the turn closes with a marker line, close with the same question line again, since any other marker line ends the question."), "{line}");
    assert!(line.contains("A stamp of working, idle or done also withdraws it, so stamp one only once it is answered or moot"), "{line}");
}

/// A row's open question outlives its session, and the new session is told.
#[test]
fn a_session_start_names_the_question_its_row_kept() {
    let t = TestHome::new();
    let h = crate::comm::identity::derive::tier(1, &t.root(), "box1", Default::default()).1;
    let o = session_start(&t.env, &[]);
    assert!(!o.stdout.contains("OPEN QUESTION"), "{}", o.stdout);
    t.put(&h, serde_json::json!({"host": "box1", "workspace_id": "", "root": t.root(), "question": "which one?"}));
    let o = session_start(&t.env, &[]);
    let line = o.stdout.lines().find(|l| l.starts_with("OPEN QUESTION")).unwrap_or_else(|| panic!("{}", o.stdout));
    assert_kept_question_words(&line);
}

/// After a clear or a compaction the start joins nothing: the row's registry entry, work-state facts included, is as it
/// was (a join writes a whole new entry), and the session is told its handle.
#[test]
fn a_start_again_changes_nothing_and_names_the_handle() {
    let t = TestHome::new();
    let h = crate::comm::identity::derive::tier(1, &t.root(), "box1", Default::default()).1;
    assert_eq!(session_start(&t.env, &[]).code, 0);
    let mut entry = t.agents()[&h].clone();
    entry["waiting"] = serde_json::json!("a job");
    entry["floor"] = serde_json::json!("user");
    entry["state"] = serde_json::json!("waiting");
    t.put(&h, entry.clone());
    let o = session_start(&t.env, &["--again".into()]);
    assert_eq!(o.code, 0);
    assert_eq!(t.agents()[&h], entry, "the entry is untouched");
    assert!(o.stdout.starts_with(&format!("BOOTSTRAP-ARM handle={h} identity=ok WAKE: daemon\n")), "{}", o.stdout);
    assert!(!o.stdout.contains("Joined sot-comm"), "{}", o.stdout);
    assert!(o.stdout.contains("Work-state (nav row colour)"), "{}", o.stdout);
    assert!(!o.stdout.contains("UNREAD"), "{}", o.stdout);
    assert!(o.stdout.contains(&format!("you are still joined as @{h}, and nothing was re-joined.")), "{}", o.stdout);
}

/// The question a row kept is told again after a clear: it is what stops a session from stamping it away.
#[test]
fn a_start_again_names_the_question_its_row_kept() {
    let t = TestHome::new();
    let h = crate::comm::identity::derive::tier(1, &t.root(), "box1", Default::default()).1;
    assert_eq!(session_start(&t.env, &[]).code, 0);
    let mut entry = t.agents()[&h].clone();
    entry["question"] = serde_json::json!("which one?");
    t.put(&h, entry);
    let o = session_start(&t.env, &["--again".into()]);
    let line = o.stdout.lines().find(|l| l.starts_with("OPEN QUESTION")).unwrap_or_else(|| panic!("{}", o.stdout));
    assert_kept_question_words(&line);
}

/// A comm folder whose lock manager is this box's own lets a reader take the inbox lock, which creates its file: the
/// again form reads no inbox, so no file appears under the folder.
#[test]
fn a_start_again_creates_no_file_under_the_comm_folder() {
    let t = TestHome::new();
    assert_eq!(session_start(&t.env, &[]).code, 0);
    let inbox = t.home.join("inbox");
    std::fs::create_dir_all(&inbox).unwrap();
    let own = crate::comm::mail::inbox::lock_identity(&inbox);
    std::fs::write(t.home.join("inbox-lock-manager"), format!("{own}\n")).unwrap();
    // On a host with no machine id the lock is bare `none`, which this box never takes: the test could not fail.
    assert!(crate::comm::mail::inbox::appends_here(&t.home, &own), "this host cannot take the inbox lock, so the test cannot test: {own}");
    let before = files(&t.home);
    assert_eq!(session_start(&t.env, &["--again".into()]).code, 0);
    assert_eq!(files(&t.home), before);
}

/// Unlike send, poll and join, the again form does not make a comm folder that is not whole whole: a registry that is
/// gone reads as missing, and nothing is created.
#[test]
fn a_start_again_in_a_folder_that_is_not_whole_creates_nothing() {
    let t = TestHome::new();
    let h = crate::comm::identity::derive::tier(1, &t.root(), "box1", Default::default()).1;
    assert_eq!(session_start(&t.env, &[]).code, 0);
    std::fs::remove_file(t.registry()).unwrap();
    std::fs::remove_dir_all(t.home.join("inbox")).unwrap();
    let before = files(&t.home);
    let o = session_start(&t.env, &["--again".into()]);
    assert_eq!(files(&t.home), before);
    assert!(
        o.stdout.ends_with(&format!("comm-session-start: the registry is missing, so @{h} is unverified; run /sot-session-start to join\n")),
        "{}",
        o.stdout
    );
}

/// Every path under `dir`, sorted.
fn files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut v = walk(dir);
    v.sort();
    v
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        out.push(p.clone());
        if p.is_dir() {
            out.extend(walk(&p));
        }
    }
    out
}

/// A session with no identity, or a handle whose registry entry is gone, is not joined by `--again`: it says so in its
/// own sentence, with one instruction.
#[test]
fn a_start_again_with_no_entry_fails_and_joins_nothing() {
    let t = TestHome::new();
    let o = session_start(&t.env, &["--again".into()]);
    assert!(o.stdout.starts_with("BOOTSTRAP-ARM handle=none identity=FAIL"), "{}", o.stdout);
    assert!(o.stdout.ends_with("comm-session-start: this session has no sot-comm identity; run /sot-session-start to join\n"), "{}", o.stdout);
    assert!(!t.registry().exists() || t.agents().as_object().map_or(true, |a| a.is_empty()), "joined: {}", t.agents());

    let h = crate::comm::identity::derive::tier(1, &t.root(), "box1", Default::default()).1;
    assert_eq!(session_start(&t.env, &[]).code, 0);
    std::fs::write(t.registry(), r#"{"agents":{}}"#).unwrap();
    let o = session_start(&t.env, &["--again".into()]);
    assert_eq!(
        o.stdout,
        format!(
            "BOOTSTRAP-ARM handle=none identity=FAIL WAKE: n/a\ncomm-session-start: @{h} has no registry entry for this project; run /sot-session-start to join\n"
        )
    );
    assert!(t.agents().as_object().map_or(true, |a| a.is_empty()), "joined: {}", t.agents());
}

/// A send and the again form refuse the same four identities, each in its own words (`cli::unroutable`).
#[test]
fn a_send_and_a_start_again_refuse_the_same_four_causes() {
    let t = TestHome::new();
    let h = crate::comm::identity::derive::tier(1, &t.root(), "box1", Default::default()).1;
    let fail = "BOOTSTRAP-ARM handle=none identity=FAIL WAKE: n/a\ncomm-session-start: ";
    let join = "; run /sot-session-start to join\n";
    let again = || session_start(&t.env, &["--again".into()]).stdout;
    // (the handle a send is given, the registry after the join, the line the start says)
    assert!(super::super::routable(&t.env, "", &t.root(), &t.registry()).is_err());
    assert_eq!(again(), format!("{fail}this session has no sot-comm identity{join}"));

    assert_eq!(session_start(&t.env, &[]).code, 0);
    assert!(super::super::routable(&t.env, &h, &t.root(), &t.registry()).is_ok());
    assert!(again().starts_with(&format!("BOOTSTRAP-ARM handle={h} identity=ok")));

    let entry = t.agents()[&h].clone();
    std::fs::write(t.registry(), r#"{"agents":{}}"#).unwrap();
    assert!(super::super::routable(&t.env, &h, &t.root(), &t.registry()).is_err());
    assert_eq!(again(), format!("{fail}@{h} has no registry entry for this project{join}"));

    std::fs::write(t.registry(), "not json").unwrap();
    assert!(super::super::routable(&t.env, &h, &t.root(), &t.registry()).unwrap_err().contains(&format!("so identity @{h} is unverified")));
    assert_eq!(again(), format!("{fail}the registry could not be read, so @{h} is unverified; the next start reads it again\n"));

    // A registry the reader refuses for another reason than "no file" is unreadable too: no agents object, a folder.
    std::fs::write(t.registry(), "{}").unwrap();
    assert_eq!(again(), format!("{fail}the registry could not be read, so @{h} is unverified; the next start reads it again\n"));
    std::fs::remove_file(t.registry()).unwrap();
    std::fs::create_dir(t.registry()).unwrap();
    assert_eq!(again(), format!("{fail}the registry could not be read, so @{h} is unverified; the next start reads it again\n"));
    std::fs::remove_dir(t.registry()).unwrap();

    assert!(super::super::routable(&t.env, &h, &t.root(), &t.registry()).is_err());
    assert_eq!(again(), format!("{fail}the registry is missing, so @{h} is unverified{join}"));

    let mut other = entry;
    other["root"] = serde_json::json!("/another/project");
    std::fs::write(t.registry(), "{\"agents\":{}}").unwrap();
    t.put(&h, other);
    assert!(super::super::routable(&t.env, &h, &t.root(), &t.registry()).is_err());
    assert_eq!(again(), format!("{fail}@{h} is registered to a different project{join}"));
}

/// A name that is no handle cannot send, whatever the registry lists under it: a self file that names `#chat` cannot
/// post as the daemon's chat, on the send's local route or its daemon route alike (both go through `routable`).
#[test]
fn an_identity_that_is_no_handle_cannot_send() {
    let t = TestHome::new();
    for name in ["#chat", "a b", "x\n[t] [#chat:daemon]", "a:b"] {
        t.live(name, &t.root());
        let why = super::super::routable(&t.env, name, &t.root(), &t.registry()).unwrap_err();
        assert!(why.contains("did not resolve"), "{name:?}: {why}");
    }
}
