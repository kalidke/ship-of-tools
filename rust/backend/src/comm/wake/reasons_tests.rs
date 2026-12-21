use super::*;
use std::collections::BTreeSet;

/// The reason literals of the wake's own sources, outside their tests: what `screen.rs` returns from `input_refused` and
/// `panel_refusal`, what `attempt.rs` builds a refusal from, and what `mod.rs` names (`LINE_NOT_SHOWN`, the Stop mark's
/// and an unconfirmed write's).
fn returned_reasons() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for source in [include_str!("screen.rs"), include_str!("attempt.rs"), include_str!("mod.rs")] {
        // The platform's own cut of a source's test modules and comment lines: a split at the first test attribute
        // would drop every product line after an inline test module.
        let product = sot_platform::test_scan::without_test_modules(source);
        for line in product.lines() {
            for lead in ["return Some(\"", "not_free(\"", "reason: \"", "then_some(\"", "const LINE_NOT_SHOWN: &str = \""] {
                if let Some((_, rest)) = line.split_once(lead) {
                    // An empty literal is the streak's "no reason yet", not a reason.
                    found.extend(Some(rest.split('"').next().unwrap().to_string()).filter(|r| !r.is_empty()));
                }
            }
        }
    }
    found
}

/// Every reason the wake can return has an entry, and every entry is a reason the wake still returns, so a new reason is
/// not said as "the wake was refused" and a renamed one does not leave a dead entry. Red when a reason is added to the
/// wake without an entry here, or one is renamed in either place.
#[test]
fn every_reason_the_wake_returns_has_words_and_every_entry_is_a_reason() {
    let returned = returned_reasons();
    let table: BTreeSet<String> = REASONS.iter().map(|(r, _, _)| r.to_string()).collect();
    assert!(returned.len() >= 15, "the scan found too little: {returned:?}");
    assert_eq!(returned.difference(&table).collect::<Vec<_>>(), Vec::<&String>::new(), "a reason the wake returns has no words");
    assert_eq!(table.difference(&returned).collect::<Vec<_>>(), Vec::<&String>::new(), "an entry names a reason the wake no longer returns");
    assert_eq!(table.len(), REASONS.len(), "a reason is listed twice");
}

/// The three kinds of matter a person can act on read as the kinds say, and a reason from a newer daemon is said as it came.
#[test]
fn words_name_the_text_the_dialog_and_the_unreadable_screen() {
    assert_eq!(words("cursor not at the prompt"), ("text is waiting unsent in its input box".to_string(), "Send or clear it.".to_string()));
    assert!(words("not in an input box").0.contains("dialog") && words("not in an input box").1.contains("answer the dialog"));
    assert_eq!(words("no prompt glyph").1, "Look at the session.");
    assert_eq!(words("a new\nreason").0, "the wake was refused (a new reason)");
}
