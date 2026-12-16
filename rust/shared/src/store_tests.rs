//! The store's tests: a folder in a temporary directory, no network.

use std::path::Path;

use serde_json::{json, Value as Json};

use crate::{
    Changed, Code, ReadAnswer, Record, Refusal, Removed, Set, SetResult, Since, Store, StoreError,
    Value,
};

const TASK: &str = "11111111111111111111111111111111";
const OTHER: &str = "22222222222222222222222222222222";

fn task(id: &str, title: &str) -> Record {
    let mut r = Record {
        kind: "task".into(),
        id: id.into(),
        ..Record::default()
    };
    r.fields.insert("title".into(), Value::Text(title.into()));
    r
}

fn read(whole: bool, records: Vec<Record>, since: Json) -> ReadAnswer {
    ReadAnswer {
        whole,
        records,
        since: Since::parse(&since.to_string()).unwrap(),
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
    Store::open(&dir.join("shared")).unwrap()
}

fn answer(id: &str, results: Vec<SetResult>) -> Changed {
    Changed {
        change_id: id.into(),
        position: 7,
        sets: results,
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
    // Asked twice, the next change is the same one with the same id: a lost answer is sent again as it was.
    assert_eq!(store.next().unwrap().change_id, first);

    store
        .answered(&answer(&first, vec![SetResult::Applied]))
        .unwrap();
    assert_eq!(store.next().unwrap().change_id, second);
    let store = open(dir.path());
    assert_eq!(store.next().unwrap().change_id, second);
    assert_eq!(store.view()["waiting"].as_array().unwrap().len(), 1);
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
    assert_eq!(store.view()["conflicts"], held);

    // The conflict is in the copy's file: a reopen holds it, with nothing flushed by the caller.
    let mut store = open(dir.path());
    assert_eq!(store.view()["conflicts"], held);

    // A new change of another field of the record keeps it; one of the same field clears it.
    store
        .queue(
            vec![set(TASK, "state", Value::Null, Value::Text("n".into()))],
            101,
            "page",
        )
        .unwrap();
    assert_eq!(store.view()["conflicts"], held);
    store.queue(title(TASK, "theirs"), 102, "page").unwrap();
    assert_eq!(store.view()["conflicts"], json!([]));
    assert_eq!(open(dir.path()).view()["conflicts"], json!([]));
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
    assert_eq!(store.view()["waiting"].as_array().unwrap().len(), 256);

    // Nine changes of 32 sets of 4,096 bytes are past 1 MiB.
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let big = |n: usize| -> Vec<Set> {
        (0..32)
            .map(|i| {
                set(
                    &format!("{n:030}{i:02x}"),
                    "title",
                    Value::Null,
                    Value::Text("x".repeat(4096)),
                )
            })
            .collect()
    };
    let mut queued = 0;
    let refused = loop {
        match store.queue(big(queued), 1, "page") {
            Ok(_) => queued += 1,
            Err(e) => break e,
        }
    };
    assert!(
        matches!(refused, StoreError::Full(_)) && (7..=8).contains(&queued),
        "{queued}"
    );
    let file = dir.path().join("shared/outbox.json");
    assert!(std::fs::metadata(&file).unwrap().len() <= 1 << 20);
}

#[test]
fn a_whole_read_drops_records_and_a_removed_one_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(
        false,
        vec![task(TASK, "a"), task(OTHER, "b")],
        json!("s1"),
    ));
    store.flush().unwrap();
    assert_eq!(
        open(dir.path()).view()["records"].as_array().unwrap().len(),
        2
    );

    let mut gone = read(false, vec![], json!("s2"));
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
    let records = store.view()["records"].clone();
    assert_eq!(records.as_array().unwrap().len(), 1);
    assert_eq!(records[0]["id"], TASK);

    store.apply_read(&read(true, vec![task(OTHER, "c")], json!("s3")));
    let records = store.view()["records"].clone();
    assert_eq!(records.as_array().unwrap().len(), 1);
    assert_eq!(records[0]["id"], OTHER);
    assert_eq!(store.since().as_str(), r#""s3""#);
}

#[test]
fn a_read_replaces_a_record_and_merges_names_and_the_copy_reopens() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    let mut first = read(false, vec![task(TASK, "a")], json!({"p": 1}));
    first.names.insert("m1".into(), "Ann".into());
    store.apply_read(&first);
    let mut second = read(false, vec![task(TASK, "b")], json!({"p": 2}));
    second.names.insert("m2".into(), "Bo".into());
    store.apply_read(&second);
    store.flush().unwrap();

    let store = open(dir.path());
    let view = store.view();
    assert_eq!(view["records"].as_array().unwrap().len(), 1);
    assert_eq!(view["records"][0]["fields"]["title"], "b");
    assert_eq!(view["names"], json!({"m1": "Ann", "m2": "Bo"}));
    assert_eq!(store.since().as_str(), r#"{"p":2}"#);
}

#[test]
fn a_read_not_flushed_is_lost_and_the_older_since_stands() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(false, vec![task(TASK, "a")], json!(1)));
    store.flush().unwrap();
    store.apply_read(&read(false, vec![task(OTHER, "b")], json!(2)));
    drop(store);
    let store = open(dir.path());
    assert_eq!(store.since().as_str(), "1");
    assert_eq!(store.view()["records"].as_array().unwrap().len(), 1);
}

#[test]
fn a_damaged_copy_is_set_aside_and_the_store_starts_empty() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(false, vec![task(TASK, "a")], json!("s")));
    store.flush().unwrap();
    store.queue(title(TASK, "kept"), 1, "page").unwrap();
    drop(store);

    let cache = dir.path().join("shared/cache.json");
    std::fs::write(&cache, b"{\"version\": 1, \"records\": [").unwrap();
    let store = open(dir.path());
    assert_eq!(store.since().as_str(), "null");
    assert_eq!(store.view()["records"], json!([]));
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
    assert_eq!(open(dir.path()).since().as_str(), "null");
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
        br#"{"version": 2, "changes": []}"#,
        b"\xff\xfe",
    ] {
        std::fs::write(&file, bytes).unwrap();
        let e = Store::open(&dir.path().join("shared"))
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
    assert_eq!(store.revision(), 1);
    assert!(store.apply_read(&read(false, vec![task(TASK, "a")], json!(1))));
    assert_eq!(store.revision(), 2);
    // The same record again, a new `since`: nothing a page shows changed.
    assert!(!store.apply_read(&read(false, vec![task(TASK, "a")], json!(2))));
    assert_eq!(store.revision(), 2);
    assert!(!store.apply_read(&read(true, vec![task(TASK, "a")], json!(3))));
    assert_eq!(store.revision(), 2);
    assert!(store.apply_read(&read(true, vec![], json!(4))));
    assert_eq!(store.revision(), 3);

    let id = store.queue(title(TASK, "x"), 1, "page").unwrap();
    assert_eq!(store.revision(), 4);
    let conflict = SetResult::Conflict {
        stored: Value::Null,
    };
    store.answered(&answer(&id, vec![conflict])).unwrap();
    assert_eq!(store.revision(), 5);
    store.queue(title(TASK, "y"), 2, "page").unwrap();
    assert_eq!(store.revision(), 6);
    store.moved();
    assert_eq!(store.revision(), 7);
    assert_eq!(open(dir.path()).revision(), 1);
}

#[cfg(unix)]
#[test]
fn both_files_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    store.apply_read(&read(false, vec![task(TASK, "a")], json!(1)));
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
    assert_eq!(store.revision(), 1);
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
fn the_since_the_server_sent_is_kept_byte_for_byte_across_a_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(dir.path());
    for form in [r#"{"p":12,"e":"abc"}"#, "18446744073709551616", "1e3"] {
        let answer: ReadAnswer = serde_json::from_str(&format!(r#"{{"since": {form}}}"#)).unwrap();
        store.apply_read(&answer);
        store.flush().unwrap();
        assert_eq!(store.since().as_str(), form);
        assert_eq!(open(dir.path()).since().as_str(), form);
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
        let held = |s: &Store| s.view()["refused"].clone();
        let shown = json!([{"change_id": first, "made_at": 100, "sets": title(TASK, "one"), "code": code, "words": "no"}]);
        assert_eq!(held(&store), shown);
        // On disk before it returned: a reopen holds the refused entry and the queue without the change.
        let store = open(dir.path());
        assert_eq!(held(&store), shown);
        assert_eq!(store.view()["waiting"].as_array().unwrap().len(), 1);
        assert_eq!(store.next().unwrap().change_id, second);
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
    assert_eq!(store.view()["refused"], json!([]));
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
    assert_eq!(store.view()["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(store.view()["refused"].as_array().unwrap().len(), 1);

    let before = store.revision();
    store.dismiss(&refused).unwrap();
    assert_eq!(store.view()["refused"], json!([]));
    assert_eq!(store.view()["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(store.revision(), before + 1);
    store.dismiss(&conflicted).unwrap();
    assert_eq!(store.view()["conflicts"], json!([]));
    assert_eq!(store.revision(), before + 2);
    let again = store.revision();
    store.dismiss(&conflicted).unwrap();
    store.dismiss(&refused).unwrap();
    assert_eq!(store.revision(), again);
    let store = open(dir.path());
    assert_eq!(
        (
            store.view()["refused"].clone(),
            store.view()["conflicts"].clone()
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
        store.flush().unwrap();
        // The copy as held, and as read back from its file.
        for store in [&store, &open(dir.path())] {
            let view = store.view();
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
            assert_eq!(
                store.since().as_str(),
                copy["since"].to_string(),
                "{}",
                r["name"]
            );
        }
    }
}
