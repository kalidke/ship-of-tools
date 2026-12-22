//! The store's tests: a folder in a temporary directory, no network.

use std::path::Path;

use serde_json::{json, Value as Json};

use crate::{
    Change, Changed, Code, Key, ReadAnswer, Record, Refusal, Removed, Set, SetResult, Store,
    StoreError, Value,
};

const TASK: &str = "11111111111111111111111111111111";
const OTHER: &str = "22222222222222222222222222222222";
const WS: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
const ME: &str = "a1a2a3a4a5a6a7a8a9aaabacadaeaf00";

fn task(id: &str, title: &str) -> Record {
    let mut r = Record {
        kind: "task".into(),
        id: id.into(),
        ..Record::default()
    };
    r.fields.insert("title".into(), Value::Text(title.into()));
    r
}

fn read(whole: bool, records: Vec<Record>, since: &str) -> ReadAnswer {
    ReadAnswer {
        whole,
        records,
        since: Some(since.into()),
        ..ReadAnswer::default()
    }
}

fn set(id: &str, field: &str, expected: Value, value: Value) -> Set {
    Set {
        kind: "task".into(),
        id: id.into(),
        field: field.into(),
        expected,
        value,
    }
}

fn title(id: &str, value: &str) -> Vec<Set> {
    vec![set(id, "title", Value::Null, Value::Text(value.into()))]
}

fn open(dir: &Path) -> Store {
    Store::open(&dir.join("shared"), WS, ME).unwrap()
}

fn answer(id: &str, results: Vec<SetResult>) -> Changed {
    Changed {
        change_id: id.into(),
        position: 7,
        sets: results,
    }
}

/// The store's `view()` as the JSON a page is given.
trait Shown {
    fn shown(&self) -> Json;
}

impl Shown for Store {
    fn shown(&self) -> Json {
        serde_json::to_value(self.view()).unwrap()
    }
}

fn words(e: StoreError) -> String {
    e.to_string()
}

#[test]
fn a_queued_change_survives_a_reopen_and_its_answer_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let first = store.queue(title(TASK, "one"), 100, "page").unwrap();
    let second = store.queue(title(OTHER, "two"), 101, "page").unwrap();
    assert!(crate::is_id(&first) && first != second);

    let mut store = open(dir.path());
    let next = store.next().unwrap();
    assert_eq!(
        (next.change_id.as_str(), next.made_at, next.via.as_str()),
        (first.as_str(), 100, "page")
    );
    assert_eq!(next.sets, title(TASK, "one"));
    // The change is held as it is sent: the workspace and the person it is for are in it.
    assert_eq!(
        (next.workspace.as_str(), next.for_member.as_deref()),
        (WS, Some(ME))
    );
    // Asked twice, the next change is the same one with the same id: a lost answer is sent again as it was.
    assert_eq!(store.next().unwrap().change_id, first);

    store
        .answered(&answer(&first, vec![SetResult::Applied]))
        .unwrap();
    assert_eq!(store.next().unwrap().change_id, second);
    let store = open(dir.path());
    assert_eq!(store.next().unwrap().change_id, second);
    // The first, answered and not yet read back, is listed beside the queued second.
    assert_eq!(store.shown()["waiting"].as_array().unwrap().len(), 2);
}

#[test]
fn an_answer_that_is_not_the_next_changes_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    assert!(store.answered(&answer(TASK, vec![])).is_err());
    store.queue(title(TASK, "one"), 100, "page").unwrap();
    assert!(store
        .answered(&answer(OTHER, vec![SetResult::Applied]))
        .is_err());
    assert!(store.next().is_some());
}

#[test]
fn a_conflict_is_kept_and_a_new_change_of_the_field_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let id = store.queue(title(TASK, "mine"), 100, "page").unwrap();
    store
        .answered(&answer(
            &id,
            vec![SetResult::Conflict {
                stored: Value::Text("theirs".into()),
            }],
        ))
        .unwrap();
    let held = json!([{"change_id": id, "kind": "task", "id": TASK, "field": "title", "mine": "mine", "stored": "theirs"}]);
    assert_eq!(store.shown()["conflicts"], held);

    // The conflict is in the outbox's file: a reopen holds it, with nothing flushed by the caller.
    let mut store = open(dir.path());
    assert_eq!(store.shown()["conflicts"], held);

    // A new change of another field of the record keeps it; one of the same field clears it.
    store
        .queue(
            vec![set(TASK, "state", Value::Null, Value::Text("n".into()))],
            101,
            "page",
        )
        .unwrap();
    assert_eq!(store.shown()["conflicts"], held);
    store.queue(title(TASK, "theirs"), 102, "page").unwrap();
    assert_eq!(store.shown()["conflicts"], json!([]));
    assert_eq!(open(dir.path()).shown()["conflicts"], json!([]));
}

#[test]
fn past_256_changes_or_1_mib_the_next_is_refused_and_the_file_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    for n in 0..256 {
        store.queue(title(TASK, "x"), n, "page").unwrap();
    }
    let file = dir.path().join("shared/outbox.json");
    let before = std::fs::read(&file).unwrap();
    let e = store.queue(title(TASK, "x"), 300, "page").unwrap_err();
    assert!(matches!(e, StoreError::Full(_)), "{e}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    assert_eq!(store.shown()["waiting"].as_array().unwrap().len(), 256);

    // Changes of 15 sets of 4,000 bytes are about 63 KB each, within what can be signed, and 17 of them are past 1 MiB.
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let mut queued = 0;
    let refused = loop {
        match store.queue(big(queued), 1, "page") {
            Ok(_) => queued += 1,
            Err(e) => break e,
        }
    };
    assert!(
        matches!(refused, StoreError::Full(_)) && (15..=17).contains(&queued),
        "{queued}"
    );
    let file = dir.path().join("shared/outbox.json");
    assert!(std::fs::metadata(&file).unwrap().len() <= 1 << 20);
}

/// 15 sets of 4,000 bytes, each of its own field of its own record.
fn big(n: usize) -> Vec<Set> {
    (0..15)
        .map(|i| {
            set(
                &format!("{n:030}{i:02x}"),
                "title",
                Value::Null,
                Value::Text("x".repeat(4000)),
            )
        })
        .collect()
}

#[test]
fn a_whole_read_drops_records_and_a_removed_one_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(false, vec![task(TASK, "a"), task(OTHER, "b")], "s1"));
    assert_eq!(
        (store.records_of("task").count(), store.records_of("node").count()),
        (2, 0)
    );
    store.flush().unwrap();
    assert_eq!(
        open(dir.path()).shown()["records"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let mut gone = read(false, vec![], "s2");
    gone.removed = vec![
        Removed {
            kind: "task".into(),
            id: OTHER.into(),
        },
        Removed {
            kind: "task".into(),
            id: "33333333333333333333333333333333".into(),
        },
    ];
    store.apply_read(&gone);
    let records = store.shown()["records"].clone();
    assert_eq!(records.as_array().unwrap().len(), 1);
    assert_eq!(records[0]["id"], TASK);

    store.apply_read(&read(true, vec![task(OTHER, "c")], "s3"));
    let records = store.shown()["records"].clone();
    assert_eq!(records.as_array().unwrap().len(), 1);
    assert_eq!(records[0]["id"], OTHER);
    assert_eq!(store.since(), Some("s3"));
}

#[test]
fn a_read_replaces_a_record_and_merges_names_and_the_copy_reopens() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let mut first = read(false, vec![task(TASK, "a")], "p1");
    first.names.insert("m1".into(), "Ann".into());
    store.apply_read(&first);
    let mut second = read(false, vec![task(TASK, "b")], "p2");
    second.names.insert("m2".into(), "Bo".into());
    store.apply_read(&second);
    store.flush().unwrap();

    let store = open(dir.path());
    let view = store.shown();
    assert_eq!(view["records"].as_array().unwrap().len(), 1);
    assert_eq!(view["records"][0]["fields"]["title"], "b");
    assert_eq!(view["names"], json!({"m1": "Ann", "m2": "Bo"}));
    assert_eq!(store.since(), Some("p2"));
}

#[test]
fn a_read_not_flushed_is_lost_and_the_older_since_stands() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(false, vec![task(TASK, "a")], "1"));
    store.flush().unwrap();
    store.apply_read(&read(false, vec![task(OTHER, "b")], "2"));
    drop(store);
    let store = open(dir.path());
    assert_eq!(store.since(), Some("1"));
    assert_eq!(store.shown()["records"].as_array().unwrap().len(), 1);
}

#[test]
fn a_damaged_copy_is_set_aside_and_the_store_starts_empty() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(false, vec![task(TASK, "a")], "s"));
    store.flush().unwrap();
    store.queue(title(TASK, "kept"), 1, "page").unwrap();
    drop(store);

    let cache = dir.path().join("shared/cache.json");
    std::fs::write(&cache, b"{\"version\": 1, \"records\": [").unwrap();
    let store = open(dir.path());
    assert_eq!(store.since(), None);
    assert_eq!(store.shown()["records"], json!([]));
    assert_eq!(store.next().unwrap().sets, title(TASK, "kept"));
    let aside = dir.path().join("shared/cache.json.damaged-1");
    assert_eq!(
        std::fs::read(&aside).unwrap(),
        b"{\"version\": 1, \"records\": ["
    );
    assert!(!cache.exists());

    // A second damaged copy is set aside beside the first, never over it.
    std::fs::write(&cache, b"not json").unwrap();
    open(dir.path());
    assert_eq!(
        std::fs::read(&aside).unwrap(),
        b"{\"version\": 1, \"records\": ["
    );
    assert_eq!(
        std::fs::read(dir.path().join("shared/cache.json.damaged-2")).unwrap(),
        b"not json"
    );

    // A copy of a version this release does not know is set aside the same way.
    std::fs::write(&cache, br#"{"version": 2, "since": "x"}"#).unwrap();
    assert_eq!(open(dir.path()).since(), None);
}

#[test]
fn a_damaged_queue_refuses_the_open_and_its_bytes_are_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    open(dir.path())
        .queue(title(TASK, "one"), 1, "page")
        .unwrap();
    let file = dir.path().join("shared/outbox.json");
    for bytes in [
        &b"{\"version\": 1, \"changes\": [{"[..],
        br#"{"version": 2, "changes": [], "conflicts": [], "refused": []}"#,
        b"\xff\xfe",
    ] {
        std::fs::write(&file, bytes).unwrap();
        let e = Store::open(&dir.path().join("shared"), WS, ME)
            .err()
            .expect("the open is refused");
        assert!(matches!(e, StoreError::Damaged(_)));
        assert!(words(e).contains("outbox.json"));
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }
}

#[test]
fn the_revision_moves_for_a_change_and_not_for_a_read_that_changed_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let r = store.revision();
    assert!(store.apply_read(&read(false, vec![task(TASK, "a")], "1")));
    assert_eq!(store.revision(), r + 1);
    // The same record again, a new `since`: nothing a page shows changed.
    assert!(!store.apply_read(&read(false, vec![task(TASK, "a")], "2")));
    assert_eq!(store.revision(), r + 1);
    assert!(!store.apply_read(&read(true, vec![task(TASK, "a")], "3")));
    assert_eq!(store.revision(), r + 1);
    assert!(store.apply_read(&read(true, vec![], "4")));
    assert_eq!(store.revision(), r + 2);

    let id = store.queue(title(TASK, "x"), 1, "page").unwrap();
    assert_eq!(store.revision(), r + 3);
    let conflict = SetResult::Conflict {
        stored: Value::Null,
    };
    store.answered(&answer(&id, vec![conflict])).unwrap();
    assert_eq!(store.revision(), r + 4);
    store.queue(title(TASK, "y"), 2, "page").unwrap();
    assert_eq!(store.revision(), r + 5);
    store.moved();
    assert_eq!(store.revision(), r + 6);
}

#[test]
fn a_reader_of_the_revision_is_woken_by_every_move_of_it_and_by_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let mut reader = store.revisions();
    let mut woken = |store: &Store| {
        let woken = reader.has_changed().unwrap();
        assert_eq!(*reader.borrow_and_update(), store.revision());
        woken
    };
    assert!(!woken(&store), "nothing moved yet");
    store.apply_read(&read(false, vec![task(TASK, "a")], "1"));
    assert!(woken(&store), "a read's records");
    store.apply_read(&read(false, vec![task(TASK, "a")], "2"));
    assert!(!woken(&store), "a read that brought nothing");
    store.queue(title(TASK, "x"), 1, "page").unwrap();
    assert!(woken(&store), "a change of the person's own");
    store.moved();
    store.moved();
    assert!(woken(&store) && !woken(&store), "two moves before a look are one");
}

#[cfg(unix)]
#[test]
fn both_files_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(false, vec![task(TASK, "a")], "1"));
    store.flush().unwrap();
    store.queue(title(TASK, "x"), 1, "page").unwrap();
    for name in ["cache.json", "outbox.json"] {
        let mode = std::fs::metadata(dir.path().join("shared").join(name))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{name}");
    }
}

#[test]
fn a_set_with_an_unknown_kind_or_field_is_refused_before_it_is_queued() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let r = store.revision();
    let mut other_kind = set(TASK, "title", Value::Null, Value::Text("x".into()));
    other_kind.kind = "spaceship".into();
    let cases = [
        vec![other_kind],
        vec![set(TASK, "colour", Value::Null, Value::Text("x".into()))],
        // A field only the server sets.
        vec![set(TASK, "title", Value::Null, Value::Text("x".into())), {
            let mut s = set(TASK, "joined_through", Value::Null, Value::Text("x".into()));
            s.kind = "member".into();
            s
        }],
        // A value past the message's bound, and no set at all.
        vec![set(
            TASK,
            "title",
            Value::Null,
            Value::Text("x".repeat(4097)),
        )],
        vec![],
        // A field of a record set twice, which the server refuses as a whole.
        vec![
            set(TASK, "title", Value::Null, Value::Text("a".into())),
            set(TASK, "title", Value::Null, Value::Text("b".into())),
        ],
    ];
    for sets in cases {
        let e = store.queue(sets, 1, "page").unwrap_err();
        assert!(matches!(e, StoreError::Refused(_)), "{e}");
    }
    assert!(store.next().is_none());
    assert!(!dir.path().join("shared/outbox.json").exists());
    assert_eq!(store.revision(), r);
    let e = store
        .queue(
            vec![set(TASK, "colour", Value::Null, Value::Null)],
            1,
            "page",
        )
        .unwrap_err();
    assert!(words(e).contains("colour"));
    let twice = vec![
        set(TASK, "title", Value::Null, Value::Text("a".into())),
        set(TASK, "title", Value::Null, Value::Text("b".into())),
    ];
    assert!(words(store.queue(twice, 1, "page").unwrap_err()).contains("more than once"));
}

#[test]
fn the_since_the_server_sent_is_kept_exactly_across_a_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    for form in [
        "{\"p\":12,\"e\":\"abc\"}",
        "  größer 測定 \\ \" / ",
        "18446744073709551616",
        "",
    ] {
        store.apply_read(&read(false, vec![], form));
        store.flush().unwrap();
        assert_eq!(store.since(), Some(form));
        assert_eq!(open(dir.path()).since(), Some(form));
    }
}

fn refusal(code: Code) -> Refusal {
    Refusal {
        refused: code,
        words: "no".into(),
        now: None,
        versions: None,
    }
}

#[test]
fn a_change_the_server_refuses_as_a_whole_leaves_the_queue_and_shows_as_refused() {
    for code in [
        Code::NotAllowed,
        Code::BadRequest,
        Code::BadSignature,
        Code::TooLarge,
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut store = open(dir.path());
        let first = store.queue(title(TASK, "one"), 100, "page").unwrap();
        let second = store.queue(title(OTHER, "two"), 101, "page").unwrap();
        let before = store.revision();
        assert!(store.refuse(&first, &refusal(code)).unwrap());
        assert_eq!(store.revision(), before + 1);
        assert_eq!(store.next().unwrap().change_id, second);
        let held = |s: &Store| s.shown()["refused"].clone();
        let shown = json!([{"change_id": first, "made_at": 100, "sets": title(TASK, "one"), "code": code, "words": "no"}]);
        assert_eq!(held(&store), shown);
        // On disk before it returned: a reopen holds the refused entry and the queue without the change.
        let store = open(dir.path());
        assert_eq!(held(&store), shown);
        assert_eq!(store.shown()["waiting"].as_array().unwrap().len(), 1);
        assert_eq!(store.next().unwrap().change_id, second);
        let mut store = store;
        assert_eq!(store.refused(&first).unwrap().words, "no");
        assert!(store.refused(&second).is_none(), "a change still waiting is not refused");
        store.dismiss(&first).unwrap();
        assert!(store.refused(&first).is_none());
    }
}

#[test]
fn any_other_refusal_leaves_the_change_first_in_the_queue() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let first = store.queue(title(TASK, "one"), 100, "page").unwrap();
    let before = store.revision();
    for code in [
        Code::Unavailable,
        Code::Clock,
        Code::Replay,
        Code::TooManyReads,
        Code::Revoked,
        Code::Other,
    ] {
        assert!(!store.refuse(&first, &refusal(code)).unwrap());
    }
    assert_eq!(store.next().unwrap().change_id, first);
    assert_eq!(store.shown()["refused"], json!([]));
    assert_eq!(store.revision(), before);
    assert!(store.refuse(OTHER, &refusal(Code::NotAllowed)).is_err());
    assert_eq!(open(dir.path()).next().unwrap().change_id, first);
}

#[test]
fn dismiss_removes_the_refused_entry_and_the_changes_conflicts_and_a_second_dismiss_is_fine() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let conflicted = store.queue(title(TASK, "mine"), 100, "page").unwrap();
    let conflict = SetResult::Conflict {
        stored: Value::Null,
    };
    store
        .answered(&answer(&conflicted, vec![conflict]))
        .unwrap();
    let refused = store.queue(title(OTHER, "x"), 101, "page").unwrap();
    store.refuse(&refused, &refusal(Code::NotAllowed)).unwrap();
    assert_eq!(store.shown()["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(store.shown()["refused"].as_array().unwrap().len(), 1);

    let before = store.revision();
    store.dismiss(&refused).unwrap();
    assert_eq!(store.shown()["refused"], json!([]));
    assert_eq!(store.shown()["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(store.revision(), before + 1);
    store.dismiss(&conflicted).unwrap();
    assert_eq!(store.shown()["conflicts"], json!([]));
    assert_eq!(store.revision(), before + 2);
    let again = store.revision();
    store.dismiss(&conflicted).unwrap();
    store.dismiss(&refused).unwrap();
    assert_eq!(store.revision(), again);
    let store = open(dir.path());
    assert_eq!(
        (
            store.shown()["refused"].clone(),
            store.shown()["conflicts"].clone()
        ),
        (json!([]), json!([]))
    );
}

#[test]
fn the_copy_the_specification_gives_after_each_read_is_the_copy_the_store_holds() {
    let v: Json = serde_json::from_str(include_str!("fixtures/vectors.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    for r in v["reads"].as_array().unwrap() {
        let answer: ReadAnswer = serde_json::from_str(&r["answer"].to_string()).unwrap();
        store.apply_read(&answer);
        assert_eq!(store.server_revision(), v["revision"].as_u64(), "every read's answer says the revision");
        store.flush().unwrap();
        // The copy as held, and as read back from its file.
        for store in [&store, &open(dir.path())] {
            let view = store.shown();
            let sorted = |records: &Json| {
                let mut records: Vec<Record> = serde_json::from_value(records.clone()).unwrap();
                records.sort_by(|a, b| (&a.kind, &a.id).cmp(&(&b.kind, &b.id)));
                records
            };
            let copy = &r["copy"];
            assert_eq!(
                sorted(&view["records"]),
                sorted(&copy["records"]),
                "{}",
                r["name"]
            );
            assert_eq!(view["names"], copy["names"], "{}", r["name"]);
            assert_eq!(store.since(), copy["since"].as_str(), "{}", r["name"]);
        }
    }
}

/// Sets whose change, as the store queues it with `made_at` 1 and `via` "page", is exactly `len` bytes.
fn sets_for_body(len: usize) -> Vec<Set> {
    let mut sets: Vec<Set> = (0..16)
        .map(|i| {
            set(
                &format!("{i:032x}"),
                "title",
                Value::Null,
                Value::Text(String::new()),
            )
        })
        .collect();
    let probe = Change {
        workspace: WS.into(),
        change_id: "0".repeat(32),
        made_at: 1,
        via: "page".into(),
        for_member: Some(ME.into()),
        sets: sets.clone(),
    };
    let mut room = len - serde_json::to_vec(&probe).unwrap().len();
    for s in &mut sets {
        let n = room.min(4096);
        s.value = Value::Text("x".repeat(n));
        room -= n;
    }
    assert_eq!(room, 0);
    sets
}

#[test]
fn a_change_is_queued_as_it_is_signed_and_one_past_the_body_bound_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.queue(sets_for_body(65_536), 1, "page").unwrap();
    let bytes = serde_json::to_vec(store.next().unwrap()).unwrap();
    assert_eq!(bytes.len(), 65_536);
    // What is queued can be signed, and after a reopen it is the same bytes.
    assert!(Key::from_seed(&[7; 32])
        .sign_request(store.next().unwrap(), 1)
        .is_ok());
    assert_eq!(
        serde_json::to_vec(open(dir.path()).next().unwrap()).unwrap(),
        bytes
    );

    let file = dir.path().join("shared/outbox.json");
    let (before, r) = (std::fs::read(&file).unwrap(), store.revision());
    let e = store.queue(sets_for_body(65_537), 1, "page").unwrap_err();
    assert!(matches!(e, StoreError::Refused(_)) && words(e).contains("65536"));
    assert_eq!(
        (std::fs::read(&file).unwrap(), store.revision()),
        (before, r)
    );
}

#[test]
fn refused_changes_and_conflicts_count_toward_the_outbox_bound() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let mut ids = Vec::new();
    while let Ok(id) = store.queue(big(ids.len()), 1, "page") {
        ids.push(id);
    }
    for id in &ids {
        assert!(store.refuse(id, &refusal(Code::NotAllowed)).unwrap());
    }
    assert!(store.next().is_none());
    // The queue is empty, and the refused changes still fill the outbox: at most one more fits.
    let mut more = 0;
    let full = loop {
        match store.queue(big(100 + more), 1, "page") {
            Ok(_) => more += 1,
            Err(e) => break e,
        }
    };
    assert!(matches!(full, StoreError::Full(_)) && more <= 1, "{more}");
    assert!(words(full).contains("dismiss"));
    store.dismiss(&ids[0]).unwrap();
    store.dismiss(&ids[1]).unwrap();
    store.queue(big(200), 1, "page").unwrap();
}

#[test]
fn a_later_conflict_of_the_same_field_replaces_the_earlier_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let first = store.queue(title(TASK, "a"), 1, "page").unwrap();
    let second = store.queue(title(TASK, "b"), 2, "page").unwrap();
    for (id, stored) in [(&first, "s1"), (&second, "s2")] {
        let conflict = SetResult::Conflict {
            stored: Value::Text(stored.into()),
        };
        store.answered(&answer(id, vec![conflict])).unwrap();
    }
    let held = json!([{"change_id": second, "kind": "task", "id": TASK, "field": "title", "mine": "b", "stored": "s2"}]);
    assert_eq!(store.shown()["conflicts"], held);
    assert_eq!(open(dir.path()).shown()["conflicts"], held);
}

#[test]
fn a_change_judged_again_is_not_refused_twice_or_refused_after_it_was_applied() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let id = store.queue(title(TASK, "x"), 1, "page").unwrap();
    let file = dir.path().join("shared/outbox.json");
    let queued: Json = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    // The file as it was, with the change back in the queue after the refusal: what a resend that the server judges
    // again meets.
    let put_back = |file: &Path| {
        let mut now: Json = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        now["changes"] = queued["changes"].clone();
        std::fs::write(file, serde_json::to_vec(&now).unwrap()).unwrap();
    };
    store.refuse(&id, &refusal(Code::BadRequest)).unwrap();
    put_back(&file);
    let mut store = open(dir.path());
    assert_eq!(store.shown()["refused"].as_array().unwrap().len(), 1);
    store.refuse(&id, &refusal(Code::NotAllowed)).unwrap();
    let shown = store.shown();
    assert_eq!(shown["refused"].as_array().unwrap().len(), 1);
    assert_eq!(shown["refused"][0]["code"], "not_allowed");

    // Applied this time: nothing is left refused.
    put_back(&file);
    let mut store = open(dir.path());
    store
        .answered(&answer(&id, vec![SetResult::Applied]))
        .unwrap();
    assert_eq!(store.shown()["refused"], json!([]));
}

#[cfg(unix)]
#[test]
fn a_failed_write_changes_nothing_a_page_sees() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let first = store.queue(title(TASK, "a"), 1, "page").unwrap();
    let second = store.queue(title(OTHER, "b"), 2, "page").unwrap();
    store.refuse(&first, &refusal(Code::NotAllowed)).unwrap();
    let folder = dir.path().join("shared");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o500)).unwrap();
    let writable = std::fs::write(folder.join("probe"), b"").is_ok();
    let (shown, r) = (store.shown(), store.revision());
    let conflict = SetResult::Conflict {
        stored: Value::Null,
    };
    let failed = [
        store.dismiss(&first).is_err(),
        store.answered(&answer(&second, vec![conflict])).is_err(),
        store.refuse(&second, &refusal(Code::NotAllowed)).is_err(),
        store.queue(title(TASK, "c"), 3, "page").is_err(),
    ];
    let after = (store.shown(), store.revision());
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    if writable {
        return; // an account that ignores permissions, such as root, cannot fail a write this way
    }
    assert_eq!(failed, [true; 4]);
    assert_eq!(after, (shown, r));
    // The retry after the fault leaves one refused entry of the change, not two.
    store.refuse(&second, &refusal(Code::NotAllowed)).unwrap();
    assert_eq!(store.shown()["refused"].as_array().unwrap().len(), 2);
}

#[test]
fn the_revision_never_repeats_across_opens() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = open(dir.path());
    first.apply_read(&read(false, vec![task(TASK, "a")], "1"));
    first.flush().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    assert!(open(dir.path()).revision() > first.revision());
}

#[test]
fn a_damaged_copy_loses_nothing_of_the_persons_own_work() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let first = store.queue(title(TASK, "a"), 1, "page").unwrap();
    let second = store.queue(title(OTHER, "b"), 2, "page").unwrap();
    store.refuse(&first, &refusal(Code::NotAllowed)).unwrap();
    let conflict = SetResult::Conflict {
        stored: Value::Null,
    };
    store.answered(&answer(&second, vec![conflict])).unwrap();
    store.queue(title(TASK, "c"), 3, "page").unwrap();
    store.apply_read(&read(false, vec![task(TASK, "a")], "1"));
    store.flush().unwrap();
    std::fs::write(dir.path().join("shared/cache.json"), b"damaged").unwrap();
    let store = open(dir.path());
    let shown = store.shown();
    assert_eq!(shown["records"], json!([]));
    assert_eq!(shown["refused"].as_array().unwrap().len(), 1);
    assert_eq!(shown["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(shown["waiting"].as_array().unwrap().len(), 1);
}

#[test]
fn an_outbox_one_byte_past_the_read_bound_is_damaged_and_one_at_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    open(dir.path());
    let file = dir.path().join("shared/outbox.json");
    let empty = br#"{"version":1,"changes":[],"conflicts":[],"refused":[]}"#;
    let pad = |len: u64| {
        let mut bytes = empty.to_vec();
        bytes.resize(len as usize, b' ');
        std::fs::write(&file, &bytes).unwrap();
    };
    pad(crate::store::MAX_OUTBOX);
    assert!(Store::open(&dir.path().join("shared"), WS, ME).is_ok());
    pad(crate::store::MAX_OUTBOX + 1);
    let e = Store::open(&dir.path().join("shared"), WS, ME)
        .err()
        .expect("refused");
    assert!(matches!(e, StoreError::Damaged(_)));
}

#[test]
fn a_server_record_gives_only_its_usable_addresses() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    assert_eq!(store.addresses(), None, "no record");
    let record = |addresses: Vec<&str>| {
        let mut r = Record {
            kind: "server".into(),
            id: WS.into(),
            ..Record::default()
        };
        let list = addresses.into_iter().map(String::from).collect();
        r.fields.insert("addresses".into(), Value::List(list));
        read(false, vec![r], "s")
    };
    // An IPv6 address without its brackets, a path, a user and no port are not addresses the connection accepts.
    let bad = [
        "2001:db8::7:7443",
        "host:7443/x",
        "me@host:7443",
        "host",
        "host:0",
        "host:65536",
    ];
    store.apply_read(&record(bad.to_vec()));
    assert_eq!(store.addresses(), None, "nothing usable");
    let mixed = [
        bad[0],
        "10.0.0.1:7443",
        bad[1],
        "[2001:db8::7]:7443",
        "lab.example:7443",
    ];
    store.apply_read(&record(mixed.to_vec()));
    let want = ["10.0.0.1:7443", "[2001:db8::7]:7443", "lab.example:7443"];
    assert_eq!(
        store.addresses().unwrap(),
        want,
        "the usable ones, in order"
    );
}

/// A set of any kind, for the kinds the task helper does not make.
fn of(kind: &str, id: &str, field: &str, value: Value) -> Set {
    Set {
        kind: kind.into(),
        id: id.into(),
        field: field.into(),
        expected: Value::Null,
        value,
    }
}

#[test]
fn goals_notes_and_a_tasks_new_fields_are_queued() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let text = |t: &str| Value::Text(t.into());
    let goal = [
        of("goal", OTHER, "node", text(WS)),
        of("goal", OTHER, "title", text("Resolve the drift")),
        of("goal", OTHER, "met_when", text("the residual is under 5 nm")),
        of("goal", OTHER, "order", Value::Int(1)),
        of("goal", OTHER, "state", text("open")),
    ];
    store.queue(goal.to_vec(), 1, "page").unwrap();
    let note = [
        of("note", TASK, "node", text(WS)),
        of("note", TASK, "on", text(OTHER)),
        of("note", TASK, "text", text("thanks")),
    ];
    store.queue(note.to_vec(), 2, "page").unwrap();
    let task = ["done_when", "goal", "result"]
        .map(|f| of("task", TASK, f, text("x")))
        .into_iter()
        .chain([
            of("task", TASK, "by_person", Value::Bool(true)),
            of("task", TASK, "state", text("ready")),
        ]);
    store.queue(task.collect(), 3, "page").unwrap();
    let path = of("pointer", OTHER, "path", text("julia/pkg"));
    store.queue(vec![path], 4, "page").unwrap();
    let ended = of("pointer", OTHER, "state", text("ended"));
    store.queue(vec![ended], 4, "page").unwrap();
    // A field no kind has is still refused, a goal's included.
    let e = store.queue(vec![of("goal", OTHER, "colour", Value::Null)], 5, "page").unwrap_err();
    assert!(words(e).contains("colour"));
}

#[test]
fn what_only_a_later_revision_knows_is_told_from_what_revision_7_knew() {
    let text = |t: &str| Value::Text(t.into());
    let new = [
        of("goal", OTHER, "title", text("x")),
        of("note", OTHER, "text", text("x")),
        of("task", OTHER, "done_when", text("x")),
        of("task", OTHER, "goal", text("x")),
        of("task", OTHER, "by_person", Value::Bool(true)),
        of("task", OTHER, "result", text("x")),
        of("task", OTHER, "state", text("ready")),
        of("pointer", OTHER, "path", Value::Null),
        of("pointer", OTHER, "state", text("ended")),
    ];
    for s in &new {
        assert_eq!(crate::needs_revision(s), Some(8), "{} {}", s.kind, s.field);
    }
    let old = [
        of("task", OTHER, "title", text("x")),
        of("task", OTHER, "state", text("done")),
        of("task", OTHER, "assignee", text("x")),
        of("pointer", OTHER, "address", text("x")),
        of("node", OTHER, "name", text("x")),
    ];
    for s in &old {
        assert_eq!(crate::needs_revision(s), None, "{} {}", s.kind, s.field);
    }
}

#[test]
fn a_change_is_waiting_until_answered_and_its_conflicts_are_told_by_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let sets = vec![
        set(TASK, "title", Value::Null, Value::Text("mine".into())),
        set(TASK, "state", Value::Null, Value::Text("open".into())),
    ];
    let id = store.queue(sets, 100, "page").unwrap();
    let other = store.queue(title(OTHER, "x"), 101, "page").unwrap();
    assert!(store.is_waiting(&id) && store.is_waiting(&other));
    assert!(!store.is_waiting("no such change"));
    assert_eq!(store.conflicts_of(&id).count(), 0, "nothing answered yet");
    let theirs = SetResult::Conflict { stored: Value::Text("theirs".into()) };
    store.answered(&answer(&id, vec![theirs, SetResult::Applied])).unwrap();
    assert!(!store.is_waiting(&id) && store.is_waiting(&other), "an answered change left the queue");
    let held: Vec<_> = store.conflicts_of(&id).map(|c| (c.field.as_str(), c.stored.clone())).collect();
    assert_eq!(held, vec![("title", Value::Text("theirs".into()))], "only the set that conflicted");
    assert_eq!(store.conflicts_of(&other).count(), 0);
    store.refuse(&other, &refusal(Code::NotAllowed)).unwrap();
    assert!(!store.is_waiting(&other), "a refused change left the queue too");
}

fn pointer_set(id: &str, field: &str, value: &str) -> Set {
    of("pointer", id, field, Value::Text(value.into()))
}

/// The value of the `field` set of the change last queued.
fn queued_value(store: &Store, field: &str) -> Value {
    store.next().unwrap().sets.iter().find(|s| s.field == field).unwrap().value.clone()
}

#[test]
fn a_repository_pointers_address_is_made_from_the_remote_it_is_given_and_its_path_is_checked() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let id = "5151515151515151515151515151515a";
    let sets = |address: &str, path: Option<&str>| {
        let mut sets = vec![pointer_set(id, "type", "repository"), pointer_set(id, "address", address)];
        sets.extend(path.map(|p| pointer_set(id, "path", p)));
        sets
    };
    store.queue(sets("git@Forge.Example:Acme/Widget.git", Some("docs/guide")), 1, "page").unwrap();
    assert_eq!(queued_value(&store, "address"), Value::Text("forge.example/Acme/Widget".into()));
    assert_eq!(queued_value(&store, "path"), Value::Text("docs/guide".into()));
    // An address already in its form is the form; what names no repository is refused with words naming the way to get one.
    store.queue(sets("https://forge.example/q/r/", None), 2, "page").unwrap();
    let said = words(store.queue(sets("not a remote", None), 3, "page").unwrap_err());
    assert!(said.contains("not a repository's address") && said.contains("git remote get-url origin"), "{said}");
    for path in ["/abs", "a/", "a/../b", "./a", "a//b"] {
        let said = words(store.queue(sets("forge.example/q/r", Some(path)), 4, "page").unwrap_err());
        assert!(said.contains("not a path in a repository"), "{path}: {said}");
    }
    assert_eq!(store.shown()["waiting"].as_array().unwrap().len(), 2, "a refused change is not queued");
}

#[test]
fn a_folder_pointers_address_must_be_absolute_and_the_type_is_the_changes_or_the_stored_ones() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let id = "5151515151515151515151515151515b";
    let said = words(store.queue(vec![pointer_set(id, "type", "folder"), pointer_set(id, "address", "work/tool")], 1, "page").unwrap_err());
    assert!(said.contains("not a folder's address"), "{said}");
    store.queue(vec![pointer_set(id, "type", "folder"), pointer_set(id, "address", "/work/tool")], 2, "page").unwrap();
    // Another type, or none known, is left as given: the server checks no form and only these two are matched.
    for (kind, address) in [("slack", "work/tool"), ("page", "x")] {
        store.queue(vec![pointer_set(id, "type", kind), pointer_set(id, "address", address)], 3, "page").unwrap();
    }
    store.queue(vec![pointer_set("5151515151515151515151515151515c", "address", "anything")], 4, "page").unwrap();
    // The stored record's type decides when the change gives none.
    let mut record = Record { kind: "pointer".into(), id: id.into(), ..Record::default() };
    record.fields.insert("type".into(), Value::Text("repository".into()));
    store.apply_read(&read(true, vec![record], "1"));
    store.queue(vec![pointer_set(id, "address", "ssh://git@host.example:2222/q/r.git")], 5, "page").unwrap();
    let waiting = store.shown()["waiting"].clone();
    let last = waiting.as_array().unwrap().last().unwrap()["sets"][0]["value"].clone();
    assert_eq!(last, json!("host.example/q/r"));
}

#[test]
fn what_a_client_reads_as_settable_is_the_table_the_check_reads_and_every_field_in_it_passes_the_check() {
    let table = crate::settable(None);
    let listed = table.as_object().unwrap();
    assert_eq!(listed.len(), crate::store::SETTABLE.len(), "every kind of the table, no other");
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    for (kind, fields) in crate::store::SETTABLE {
        assert_eq!(listed[kind], serde_json::json!(fields), "{kind}");
        // One change of every field of the kind, null each (a value is not what the check is asked here), a link's
        // fields in the forms the check holds them to.
        let value = |f: &str| match (kind, f) {
            ("link", "node" | "to") => Value::Text(WS.into()),
            ("link", "type") => Value::Text("part_of".into()),
            _ => Value::Null,
        };
        let sets: Vec<Set> = fields.iter().map(|f| of(kind, OTHER, f, value(f))).collect();
        store.queue(sets, 1, "page").unwrap_or_else(|e| panic!("{kind}: {}", words(e)));
    }
    // And a field the table does not list is refused, for a kind it does.
    let e = store.queue(vec![of("goal", OTHER, "colour", Value::Null)], 2, "page").unwrap_err();
    assert!(words(e).contains("colour"));
}

const LINK: &str = "33333333333333333333333333333333";

fn link_set(field: &str, value: Value) -> Set {
    of("link", LINK, field, value)
}

fn link_make(to: &str, kind: &str) -> Vec<Set> {
    let text = |t: &str| Value::Text(t.into());
    vec![link_set("node", text(TASK)), link_set("to", text(to)), link_set("type", text(kind))]
}

fn link_record() -> Record {
    let mut record = Record { kind: "link".into(), id: LINK.into(), ..Record::default() };
    for set in link_make(OTHER, "depends_on") {
        record.fields.insert(set.field, set.value);
    }
    record
}

#[test]
fn a_link_is_made_with_its_node_to_and_type_and_the_check_says_which_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.queue(link_make(WS, "part_of"), 1, "page").unwrap();
    for missing in ["node", "to", "type"] {
        let sets: Vec<Set> = link_make(OTHER, "feeds").into_iter().filter(|s| s.field != missing).map(|mut s| { s.id = "44444444444444444444444444444444".into(); s }).collect();
        let said = words(store.queue(sets, 2, "page").unwrap_err());
        assert!(said.contains(&format!("no {missing}")), "{missing}: {said}");
    }
    // A change that gives only one of the three sets all three, so a later change to one of them alone is refused too.
    let said = words(store.queue(vec![link_set("type", Value::Text("feeds".into()))], 3, "page").unwrap_err());
    assert!(said.contains("no node"), "{said}");
}

#[test]
fn a_links_node_and_to_are_ids_and_its_type_is_a_word_of_at_most_32() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let word = |n: usize| format!("a{}", "b".repeat(n - 1));
    for (n, good) in [word(32), "part_of".into(), "a1_b2".into(), "a".into()].into_iter().enumerate() {
        let sets = link_make(OTHER, &good).into_iter().map(|mut s| { s.id = format!("{:032x}", n + 1); s }).collect();
        store.queue(sets, 1, "page").unwrap_or_else(|e| panic!("{good}: {}", words(e)));
    }
    for bad in [word(33), String::new(), "Part".into(), "1up".into(), "_x".into(), "part-of".into(), "part of".into(), "pärt".into()] {
        let said = words(store.queue(link_make(OTHER, &bad), 2, "page").unwrap_err());
        assert!(said.contains("a link's type is a single lowercase word of 1 to 32"), "{bad:?}: {said}");
    }
    let non_text = link_make(OTHER, "x").into_iter().map(|s| if s.field == "type" { link_set("type", Value::Int(1)) } else { s }).collect();
    assert!(words(store.queue(non_text, 2, "page").unwrap_err()).contains("a link's type"));
    for (field, bad) in [("node", "short"), ("to", "ABCDEFABCDEFABCDEFABCDEFABCDEFAB"), ("to", "")] {
        let sets = link_make(OTHER, "x").into_iter().map(|s| if s.field == field { link_set(field, Value::Text(bad.into())) } else { s }).collect();
        let said = words(store.queue(sets, 2, "page").unwrap_err());
        assert!(said.contains(&format!("a link's {field} is the id of a node")), "{field} {bad:?}: {said}");
    }
}

#[test]
fn a_links_state_is_active_ended_or_null() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(true, vec![link_record()], "1"));
    for good in [Value::Null, Value::Text("active".into()), Value::Text("ended".into())] {
        store.queue(vec![link_set("state", good)], 1, "page").unwrap();
    }
    for bad in [Value::Text("done".into()), Value::Text("Ended".into()), Value::Int(1), Value::Bool(true)] {
        let said = words(store.queue(vec![link_set("state", bad)], 2, "page").unwrap_err());
        assert!(said.contains("a link's state is active or ended"), "{said}");
    }
}

#[test]
fn a_links_state_is_set_alone_on_a_link_the_copy_does_not_hold_yet() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    // Made and answered, not yet read back: ending it is not a make, so it needs none of the three.
    let id = store.queue(link_make(WS, "feeds"), 1, "page").unwrap();
    store.answered(&answer(&id, vec![SetResult::Applied; 3])).unwrap();
    store.queue(vec![link_set("state", Value::Text("ended".into()))], 2, "page").unwrap();
}

#[test]
fn a_link_is_only_in_revision_9_and_a_server_older_than_it_is_told_from_the_set() {
    let text = |t: &str| Value::Text(t.into());
    for field in ["node", "to", "type", "state"] {
        assert_eq!(crate::needs_revision(&link_set(field, text("x"))), Some(9), "{field}");
    }
    assert_eq!(crate::needs_revision(&of("goal", OTHER, "title", text("x"))), Some(8));
    assert_eq!(crate::needs_revision(&of("task", OTHER, "title", text("x"))), None);
    assert!(crate::settable(None)["link"] == serde_json::json!(["node", "to", "type", "state"]));
}

fn said(revision: Json) -> ReadAnswer {
    serde_json::from_value(json!({ "since": "1", "revision": revision })).unwrap()
}

#[test]
fn the_servers_revision_is_what_the_last_read_said_and_unknown_when_it_said_none_or_a_malformed_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    assert_eq!(store.server_revision(), None);
    store.apply_read(&said(json!(10)));
    assert_eq!(store.server_revision(), Some(10));
    // An answer without it after one with it makes it unknown again.
    store.apply_read(&serde_json::from_value(json!({ "since": "2" })).unwrap());
    assert_eq!(store.server_revision(), None);
    for malformed in [json!("10"), json!(-1), json!(9.5), json!(null), json!([10]), json!({})] {
        store.apply_read(&said(json!(9)));
        store.apply_read(&said(malformed.clone()));
        assert_eq!(store.server_revision(), None, "{malformed}");
    }
    // It is not in the copy's file: a reopened store does not know it, and a copy without it opens.
    store.apply_read(&said(json!(9)));
    store.flush().unwrap();
    assert_eq!(open(dir.path()).server_revision(), None);
}

#[test]
fn a_change_of_the_servers_revision_moves_the_revision_a_page_asks_after() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&said(json!(9)));
    let before = store.revision();
    assert!(!store.apply_read(&said(json!(9))) && store.revision() == before);
    assert!(store.apply_read(&said(json!(10))) && store.revision() > before);
}

#[test]
fn an_answer_that_differs_only_in_the_servers_revision_writes_nothing_and_moves_the_count() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&said(json!(9)));
    store.flush().unwrap();
    let file = dir.path().join("shared").join("cache.json");
    std::fs::remove_file(&file).unwrap();
    let before = store.revision();
    assert!(store.apply_read(&said(json!(10))));
    store.flush().unwrap();
    assert!(!file.exists(), "a revision alone is not a change of the copy");
    assert!(store.revision() > before);
}

#[test]
fn settable_leaves_out_what_the_known_revision_lacks_and_is_the_whole_table_unknown() {
    let at = |r| crate::settable(Some(r));
    assert_eq!(crate::settable(None), at(11));
    assert_eq!(at(11), at(12));
    assert_eq!(at(9), at(10));
    assert_eq!(at(11)["node"], json!(["type", "name", "state", "top_level"]));
    assert_eq!(at(10)["node"], json!(["type", "name", "state"]));
    assert!(at(9)["link"].is_array() && at(9)["goal"].is_array() && at(9)["task"].as_array().unwrap().contains(&json!("result")));
    let eight = at(8);
    assert!(eight.get("link").is_none() && eight["goal"].is_array() && eight["note"].is_array());
    let seven = at(7);
    assert!(seven.get("link").is_none() && seven.get("goal").is_none() && seven.get("note").is_none());
    assert_eq!(seven["task"], json!(["node", "title", "state", "assignee", "date"]));
    assert_eq!(seven["pointer"], json!(["node", "type", "address", "role"]));
    assert_eq!(seven["node"], json!(["type", "name", "state"]));
}

fn top_level_set(ids: &[&str]) -> Set {
    let list = |l: &[&str]| Value::List(l.iter().map(|t| t.to_string()).collect());
    Set { kind: "node".into(), id: OTHER.into(), field: "top_level".into(), expected: list(&["a"]), value: list(ids) }
}

#[test]
fn a_change_the_known_revision_lacks_is_refused_when_queued_with_words_naming_the_revision() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let ready = || vec![of("task", OTHER, "state", Value::Text("ready".into()))];
    // Unknown, all of it is queued, as before the revision was read.
    store.queue(link_make(WS, "feeds"), 1, "page").unwrap();
    store.queue(ready(), 1, "page").unwrap();
    let waiting = store.shown()["waiting"].as_array().unwrap().len();
    store.apply_read(&said(json!(8)));
    let e = words(store.queue(link_make(WS, "feeds"), 2, "page").unwrap_err());
    assert!(e.contains("revision 9") && e.contains("revision 8") && e.contains("a link record"), "{e}");
    store.apply_read(&said(json!(7)));
    let e = words(store.queue(ready(), 2, "page").unwrap_err());
    assert!(e.contains("revision 8") && e.contains("revision 7") && e.contains("state ready"), "{e}");
    let e = words(store.queue(vec![of("goal", OTHER, "title", Value::Null)], 2, "page").unwrap_err());
    assert!(e.contains("revision 7"), "{e}");
    // Nothing was queued by a refusal, and what was queued before stays for the server to answer.
    assert_eq!(store.shown()["waiting"].as_array().unwrap().len(), waiting);
    // What the revision has is queued.
    store.queue(title(TASK, "ok"), 3, "page").unwrap();
    store.apply_read(&said(json!(9)));
    store.queue(link_make(WS, "feeds"), 4, "page").unwrap();
}

#[test]
fn the_server_keeps_links_only_when_its_revision_is_known_and_added_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    assert!(!store.server_keeps_links(), "unknown is no, though settable(None) is the whole table");
    for (revision, keeps) in [(7, false), (8, false), (9, true), (10, true), (11, true)] {
        store.apply_read(&said(json!(revision)));
        assert_eq!(store.server_keeps_links(), keeps, "revision {revision}");
    }
    store.apply_read(&said(json!(null)));
    assert!(!store.server_keeps_links(), "a read that says none makes it unknown again");
}

#[test]
fn a_nodes_top_level_is_only_in_revision_11_and_is_queued_whole_as_any_other_field() {
    assert_eq!(crate::needs_revision(&top_level_set(&["b", "a"])), Some(11));
    assert_eq!(crate::needs_revision(&of("node", OTHER, "name", Value::Text("x".into()))), None);
    assert!(crate::settable(None)["node"].as_array().unwrap().contains(&json!("top_level")));
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    // Unknown, the whole table: it is queued, and the server's own refusal would reach the person.
    store.queue(vec![top_level_set(&["b", "a"])], 1, "page").unwrap();
    store.apply_read(&said(json!(10)));
    let e = words(store.queue(vec![top_level_set(&["b", "a"])], 2, "page").unwrap_err());
    assert!(e.contains("revision 11") && e.contains("revision 10") && e.contains("the field top_level of a node"), "{e}");
    store.apply_read(&said(json!(11)));
    store.queue(vec![top_level_set(&["b", "a"])], 3, "page").unwrap();
    // An emptied list is a list; whose node it is on, its length and its expected value are the server's checks alone.
    store.queue(vec![top_level_set(&[])], 4, "page").unwrap();
}

#[test]
fn an_ended_link_is_made_active_again_by_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&said(json!(10)));
    let ended = |state: &str| vec![link_set("state", Value::Text(state.into()))];
    store.queue(ended("ended"), 1, "page").unwrap();
    let id = store.queue(ended("active"), 2, "page").unwrap();
    assert!(store.is_waiting(&id));
}

/// `record` as a read gives it after a change at `position` set `field` to `value`.
fn changed_at(id: &str, field: &str, value: &str, position: u64) -> Record {
    let mut r = task(id, "t");
    r.fields.insert(field.into(), Value::Text(value.into()));
    r.changed.position = position;
    r
}

fn waiting_ids(store: &Store) -> Vec<String> {
    let shown = store.shown();
    let ids = shown["waiting"].as_array().unwrap().iter();
    ids.map(|w| w["change_id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn an_answered_change_is_in_every_answer_until_a_read_brings_it_and_a_read_that_does_releases_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(true, vec![task(TASK, "old")], "s1"));
    store.flush().unwrap();
    let id = store.queue(title(TASK, "mine"), 1, "page").unwrap();
    let before = store.revision();
    store.answered(&answer(&id, vec![SetResult::Applied])).unwrap();
    // The server has answered and no read has: the copy still says "old", so the change is listed as waiting, with its
    // sets, and the revision moved with the answer.
    assert!(store.revision() > before);
    assert_eq!(waiting_ids(&store), vec![id.clone()]);
    assert_eq!(store.shown()["waiting"][0]["sets"][0]["value"], "mine");
    assert!(store.next().is_none() && !store.is_waiting(&id), "it is not queued: it is never sent again");

    // A read that does not carry it leaves it listed; one that does carries it in the records and releases it at the
    // flush that writes them.
    store.apply_read(&read(false, vec![changed_at(OTHER, "title", "x", 3)], "s2"));
    store.flush().unwrap();
    assert_eq!(waiting_ids(&store), vec![id.clone()]);
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "mine", 7)], "s3"));
    assert_eq!(waiting_ids(&store), vec![id.clone()], "the copy is not on disk yet, so it is still listed");
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
    assert_eq!(queued_title(&store), "mine");
}

fn queued_title(store: &Store) -> String {
    match &store.record("task", TASK).unwrap().fields["title"] {
        Value::Text(t) => t.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_answered_change_survives_a_reopen_before_its_read_and_is_not_sent_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(true, vec![task(TASK, "old")], "s1"));
    store.flush().unwrap();
    let id = store.queue(title(TASK, "mine"), 1, "page").unwrap();
    store.answered(&answer(&id, vec![SetResult::Applied])).unwrap();

    let mut store = open(dir.path());
    assert!(store.next().is_none(), "the answered change is not in the queue after a restart");
    assert_eq!(waiting_ids(&store), vec![id.clone()]);
    assert_eq!(queued_title(&store), "old");

    // The read that brings it, applied but not flushed, is lost at a crash with the change still listed: the copy on
    // disk is what the change is released against.
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "mine", 7)], "s2"));
    let mut store = open(dir.path());
    assert_eq!(waiting_ids(&store), vec![id.clone()]);
    assert_eq!(store.since(), Some("s1"));
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "mine", 7)], "s2"));
    store.flush().unwrap();
    let store = open(dir.path());
    assert!(waiting_ids(&store).is_empty() && queued_title(&store) == "mine");
}

#[test]
fn a_read_that_has_the_value_or_a_later_change_or_no_record_releases_and_a_conflict_is_not_held() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(true, vec![task(TASK, "old"), task(OTHER, "old")], "s1"));
    store.flush().unwrap();

    // Two changes of one field are answered in order and held in order; a read between them releases the first only.
    let one = store.queue(title(TASK, "one"), 1, "page").unwrap();
    let two = store
        .queue(vec![set(TASK, "title", Value::Text("one".into()), Value::Text("two".into()))], 2, "page")
        .unwrap();
    store.answered(&Changed { position: 10, ..answer(&one, vec![SetResult::Applied]) }).unwrap();
    store.answered(&Changed { position: 20, ..answer(&two, vec![SetResult::Applied]) }).unwrap();
    assert_eq!(waiting_ids(&store), vec![one.clone(), two.clone()]);
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "one", 10)], "s2"));
    store.flush().unwrap();
    assert_eq!(waiting_ids(&store), vec![two.clone()]);

    // Another member's later change replaced the result before the read: the record's position is past the change's.
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "theirs", 30)], "s3"));
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());

    // A set the server applied that changed nothing leaves the record's position where it was; its value is there.
    let same = store.queue(title(OTHER, "old"), 3, "page").unwrap();
    store.answered(&answer(&same, vec![SetResult::Applied])).unwrap();
    store.apply_read(&read(false, vec![], "s4"));
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());

    // A conflicting set is kept as a conflict and held nowhere; a change whose sets all conflicted holds nothing.
    let lost = store.queue(title(TASK, "lost"), 4, "page").unwrap();
    let stored = SetResult::Conflict { stored: Value::Text("theirs".into()) };
    store.answered(&answer(&lost, vec![stored])).unwrap();
    assert!(waiting_ids(&store).is_empty());
    assert_eq!(store.conflicts_of(&lost).count(), 1);

    // A record a read removes releases what waits on it.
    let gone = store.queue(title(OTHER, "gone"), 5, "page").unwrap();
    store.answered(&answer(&gone, vec![SetResult::Applied])).unwrap();
    let mut removal = read(false, vec![], "s5");
    removal.removed.push(Removed { kind: "task".into(), id: OTHER.into() });
    store.apply_read(&removal);
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
    // A whole answer that lacks the record says nothing of the change, which stays listed until a read brings it.
    let begun = store.queue(title(TASK, "again"), 6, "page").unwrap();
    store.apply_read(&read(true, vec![], "s6"));
    store.answered(&answer(&begun, vec![SetResult::Applied])).unwrap();
    store.flush().unwrap();
    assert_eq!(waiting_ids(&store), vec![begun]);
}

/// A store whose copy holds `TASK` and `OTHER` as "old" at position 0, flushed.
fn with_copy(dir: &Path) -> Store {
    let mut store = open(dir);
    store.apply_read(&read(true, vec![task(TASK, "old"), task(OTHER, "old")], "s1"));
    store.flush().unwrap();
    store
}

fn answer_at(store: &mut Store, sets: Vec<Set>, position: u64) -> String {
    let id = store.queue(sets, 1, "page").unwrap();
    let results = vec![SetResult::Applied; store.next().unwrap().sets.len()];
    store.answered(&Changed { position, ..answer(&id, results) }).unwrap();
    id
}

#[test]
fn a_whole_read_with_more_to_come_or_composed_before_the_change_releases_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    let id = answer_at(&mut store, title(TASK, "mine"), 10);

    // Part 1 of a whole read that does not carry the record: the change is still listed, not in neither place.
    let mut part = read(true, vec![task(OTHER, "old")], "s2");
    part.more = true;
    store.apply_read(&part);
    store.flush().unwrap();
    assert_eq!(waiting_ids(&store), vec![id.clone()]);
    // A whole read, complete, composed before the server applied the change: the same.
    store.apply_read(&read(true, vec![task(TASK, "old"), task(OTHER, "old")], "s3"));
    store.flush().unwrap();
    assert_eq!(waiting_ids(&store), vec![id.clone()]);
    // The read that carries it releases it.
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "mine", 10)], "s4"));
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
}

#[test]
fn a_removal_marks_the_change_through_a_second_read_and_when_the_read_came_before_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    answer_at(&mut store, title(TASK, "mine"), 10);
    let mut removal = read(false, vec![], "s2");
    removal.removed.push(Removed { kind: "task".into(), id: TASK.into() });
    store.apply_read(&removal);
    // A second read before the flush does not unmark it.
    store.apply_read(&read(false, vec![task(OTHER, "newer")], "s3"));
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty(), "{:?}", waiting_ids(&store));

    // The removal read applied before the answer is recorded: the answer finds the record gone.
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    let mut removal = read(false, vec![], "s2");
    removal.removed.push(Removed { kind: "task".into(), id: TASK.into() });
    store.apply_read(&removal);
    answer_at(&mut store, title(TASK, "mine"), 10);
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
}

#[test]
fn a_revert_is_not_released_before_the_change_it_reverts() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "A", 1)], "s2"));
    store.flush().unwrap();
    let one = answer_at(&mut store, title(TASK, "B"), 10);
    let two = answer_at(&mut store, vec![set(TASK, "title", Value::Text("B".into()), Value::Text("A".into()))], 20);
    // An unrelated read: the record still reads A, which is the second change's value, and the first is not there.
    store.apply_read(&read(false, vec![task(OTHER, "x")], "s3"));
    store.flush().unwrap();
    assert_eq!(waiting_ids(&store), vec![one.clone(), two.clone()]);
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "A", 20)], "s4"));
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
}

#[test]
fn a_change_answered_after_the_read_that_carried_it_is_released_by_the_next_flush() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    let id = store.queue(title(TASK, "mine"), 1, "page").unwrap();
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "mine", 10)], "s2"));
    store.flush().unwrap();
    store.answered(&Changed { position: 10, ..answer(&id, vec![SetResult::Applied]) }).unwrap();
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
    assert!(open(dir.path()).shown()["waiting"].as_array().unwrap().is_empty());
}

#[test]
fn an_answered_change_is_marked_in_the_view_and_an_unsent_one_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    let one = answer_at(&mut store, title(TASK, "mine"), 10);
    let two = store.queue(title(OTHER, "next"), 2, "page").unwrap();
    let shown = store.shown();
    let waiting = shown["waiting"].as_array().unwrap();
    let key = |id: &str| waiting.iter().find(|w| w["change_id"] == id).unwrap().get("answered").cloned();
    assert_eq!((key(&one), key(&two)), (Some(json!(true)), None));
}

#[test]
fn an_outbox_written_before_answered_changes_existed_opens_and_sends_its_queue() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let id = store.queue(title(TASK, "one"), 1, "page").unwrap();
    drop(store);
    let path = dir.path().join("shared").join("outbox.json");
    let mut file: Json = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(file.as_object_mut().unwrap().remove("answered").is_some(), "the file holds the list");
    std::fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
    let store = open(dir.path());
    assert_eq!(store.next().unwrap().change_id, id);
    assert!(waiting_ids(&store) == vec![id]);
}

#[test]
fn the_copy_is_written_before_an_answered_change_is_dropped_from_the_outbox() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    let id = answer_at(&mut store, title(TASK, "mine"), 10);
    store.apply_read(&read(false, vec![changed_at(TASK, "title", "mine", 10)], "s2"));
    // The copy cannot be written: a directory stands at its name.
    let cache = dir.path().join("shared").join("cache.json");
    std::fs::remove_file(&cache).unwrap();
    std::fs::create_dir(&cache).unwrap();
    assert!(store.flush().is_err());
    let outbox = std::fs::read_to_string(dir.path().join("shared").join("outbox.json")).unwrap();
    let file: Json = serde_json::from_str(&outbox).unwrap();
    assert_eq!(file["answered"][0]["change_id"], id.as_str(), "still on disk: {outbox}");
    assert_eq!(waiting_ids(&store), vec![id]);
}

#[test]
fn a_change_no_record_confirms_is_released_by_the_first_complete_read_sent_after_its_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    // A read is sent, then the change is answered; no read ever carries its record.
    let before = store.recorded();
    let id = answer_at(&mut store, title(TASK, "mine"), 10);
    assert_eq!(store.recorded(), before + 1);
    store.reached(before);
    store.flush().unwrap();
    assert_eq!(waiting_ids(&store), vec![id.clone()], "the read was sent before the answer was recorded");
    store.reached(store.recorded());
    assert_eq!(waiting_ids(&store), vec![id], "the copy is not written yet");
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
}

#[test]
fn a_change_held_across_a_reopen_is_released_by_the_first_complete_read_of_the_new_process() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    let id = answer_at(&mut store, title(TASK, "mine"), 10);
    drop(store);
    let mut store = open(dir.path());
    assert_eq!((store.recorded(), waiting_ids(&store)), (0, vec![id]));
    store.reached(store.recorded());
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
    assert!(waiting_ids(&open(dir.path())).is_empty());
}

#[test]
fn a_later_change_of_the_same_field_held_behind_it_is_released_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = with_copy(dir.path());
    let one = answer_at(&mut store, title(TASK, "one"), 10);
    let two = answer_at(&mut store, vec![set(TASK, "title", Value::Text("one".into()), Value::Text("two".into()))], 20);
    assert_eq!(waiting_ids(&store), vec![one, two]);
    store.reached(store.recorded());
    store.flush().unwrap();
    assert!(waiting_ids(&store).is_empty());
}
