use super::*;

const ID: &str = "12345678-1234-4567-8123-123456789abc";

#[test]
fn a_row_names_the_conversation_its_own_agents_hook_wrote_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(named(dir.path(), "claude"), None, "no hook has run");
    for (kind, file) in [("claude", "claude-session"), ("codex", "codex-thread")] {
        let file = dir.path().join(file);
        std::fs::write(&file, format!("{ID}\n")).unwrap();
        assert_eq!(named(dir.path(), kind).as_deref(), Some(ID), "{kind}");
        // The id goes into an argv: only an id's own shape does.
        for junk in [String::new(), "--continue\n".to_string(), "../another".to_string(), format!("{ID} {ID}")] {
            std::fs::write(&file, &junk).unwrap();
            assert_eq!(named(dir.path(), kind), None, "{kind}: {junk:?}");
        }
        std::fs::write(&file, ID).unwrap();
    }
    assert_eq!(named(dir.path(), "none"), None, "a shell has no conversation");
}
