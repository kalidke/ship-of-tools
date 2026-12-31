use super::*;

/// A question is another one for the person where its text or an option is, and not where the recommendation or the page is.
#[test]
fn another_text_or_option_is_another_question_and_no_other_recommendation_or_page_is() {
    let line = "Land it? Options: (a) merge; (b) send back. Recommend (a). Page: /project/decision.html";
    for again in ["Land it? Options: (a) merge; (b) send back.", "Land it? Page: /project/other.html. Options: (a) merge; (b) send back. I recommend (b), since it is late."] {
        assert!(same(line, again), "{again}");
    }
    for other in ["Land it now? Options: (a) merge; (b) send back.", "Land it? Options: (a) merge; (b) wait.", "Land it? Options: (a) send back; (b) merge.", "Land it?", ""] {
        assert!(!same(line, other), "{other}");
    }
}

/// A page names a question by the first 300 characters of its text and its options, counted as code points, and the whole of a shorter one.
#[test]
fn a_question_is_named_by_its_first_300_characters() {
    let long = "\u{1f331}".repeat(300);
    let line = format!("  {long}, or not? Options: (a) yes; (b) no. Page: /project/decision.html");
    assert!(named(&long, &line) && named(&asked(&line), &line));
    assert!(!named(&long[4..], &line), "299 of them name another question");
    assert!(named("Land it? (a) yes (b) no", "Land it? Options: (a) yes; (b) no. Recommend (a).") && !named("Land it?", "Land it? Options: (a) yes; (b) no."));
    assert!(named("Land it?", "Land it?") && !named("Land", "Land it?") && !named("Land it?", ""));
    assert!(named("", "") && !named("", "Land it?"), "an empty name is for a session that asks nothing");
}

#[test]
fn the_question_line_parses_like_the_queue() {
    let cases = [
        ("Land it? Options: (a) merge; (b) send back. Recommend (a). Page: /project/decision.html",
         "Land it?", vec![("a", "merge"), ("b", "send back")], "a", "/project/decision.html"),
        ("Just a question?", "Just a question?", vec![], "", ""),
        ("Context? Page: /project/context.html", "Context?", vec![], "", "/project/context.html"),
        ("Pick? Options: (a) first; (b) second. Recommended: b", "Pick?", vec![("a", "first"), ("b", "second")], "b", ""),
        ("Pick? Page: /project/context.html. Options: (a) α; (b) β. Recommend: (b).",
         "Pick?", vec![("a", "α"), ("b", "β")], "b", "/project/context.html"),
        ("Recommend (a) without options", "Recommend (a) without options", vec![], "", ""),
        ("Page: is not a path?", "not a path?", vec![], "", "is"),
        ("Pick? Options: (a) one. (b) two;", "Pick?", vec![("a", "one"), ("b", "two")], "", ""),
        ("Unchanged Page:/project/x", "Unchanged Page:/project/x", vec![], "", ""),
        // REAL (a card on 2026-10-27, stamped by hand): "recommend" in lower case, opened by "I". It set no
        // recommendation and made a third button, a blank (a) between a and b.
        ("Order? Options: (a) you point me to the order list and measure the axis; (b) you point me to the order list and I keep the axis from the CAD until it is measured. I recommend (a).",
         "Order?", vec![("a", "you point me to the order list and measure the axis"),
             ("b", "you point me to the order list and I keep the axis from the CAD until it is measured")], "a", ""),
        ("Pick? Options: (a) first; (b) unlike (a), second. We recommend (b)", "Pick?", vec![("a", "first"), ("b", "unlike (a), second")], "b", ""),
        // "recommend" among an option's own words had been taken for the recommendation, and the options from there on were gone
        ("Keep it? Options: (a) as you recommended before; (b) the one we recommend now; (c) none. Recommend (c).", "Keep it?",
         vec![("a", "as you recommended before"), ("b", "the one we recommend now"), ("c", "none")], "c", ""),
        ("Send it? Options: (a) Recommend a review; (b) what they recommend (see the page); (c) wait", "Send it?",
         vec![("a", "Recommend a review"), ("b", "what they recommend (see the page)"), ("c", "wait")], "", ""),
        ("Pick? Options: (a) red; (b) blue. Recommend b.", "Pick?", vec![("a", "red"), ("b", "blue")], "b", ""),
        ("Pick? Options: (a) red; (b) blue Recommend (b), since it is late", "Pick?", vec![("a", "red"), ("b", "blue")], "b", ""),
        ("Pick? Options: (a); (b) only this one. RECOMMENDED: (b)", "Pick?", vec![("b", "only this one")], "b", ""),
    ];
    for (text, question, options, recommend, page) in cases {
        let got = parts(text);
        assert_eq!(got.question, question, "{text}");
        assert_eq!(got.options.iter().map(|o| (o.key.as_str(), o.text.as_str())).collect::<Vec<_>>(), options, "{text}");
        assert_eq!(got.recommend, recommend, "{text}");
        assert_eq!(got.page, page, "{text}");
    }
}

/// The tick a card asks for is what the Queue's `parseQuestion` finds: before the options, and with words.
#[test]
fn a_card_asks_for_the_tick_only_for_words_before_the_options() {
    let cases = [
        ("Merge? Irreversible: main moves. Options: (a) yes; (b) no. Recommend (a).", "main moves."),
        ("Merge? Options: (a) yes; (b) no. Recommend (a). Irreversible: main moves. Page: /p/d.html", ""),
        ("Merge? Irreversible: Options: (a) yes; (b) no.", ""),
        ("Tag? Pane only: the tag. Irreversible: it stays. Options: (a) yes; (b) no.", "it stays. the tag."),
        ("Merge? Options: (a) yes; (b) no.", ""),
    ];
    for (line, asked) in cases {
        assert_eq!(caution(&parts(line).question), asked, "{line}");
    }
}

/// An Irreversible question (or an older Pane only one) owes a decision page unless it names one; any other question's
/// page is the session's judgment of its context, so a long question is not refused.
#[test]
fn an_irreversible_question_owes_a_page_and_length_does_not() {
    let owed = |t: &str| page_owed(t).is_some();
    assert!(owed("Merge it? Irreversible: main moves. Options: (a) merge; (b) wait. Recommend (a)."));
    assert!(!owed("Merge it? Irreversible: main moves. Options: (a) merge; (b) wait. Recommend (a). Page: /p/d.html"));
    assert!(owed("Tag it? Pane only: the tag. Options: (a) tag; (b) wait. Recommend (a)."));
    assert!(!owed("Land v0.7.0-rc.3? Options: (a) yes; (b) no. Recommend (a)."));
    assert!(!owed("The hub is on rc.3. The laptop waits. A third sentence. Cut rc.4? Options: (a) yes; (b) no. Recommend (a)."));
}

/// A wait's line addresses the person by "you" and its forms as whole words, or by naming the person as such; other
/// words that contain those letters do not.
#[test]
fn a_line_addresses_the_person_by_you_or_by_naming_them() {
    let by = |t: &str| addresses_person(t);
    assert_eq!(by("rc.8 is ready: your go").as_deref(), Some("your"));
    assert_eq!(by("Waiting for YOU to answer").as_deref(), Some("you"));
    assert_eq!(by("once you\u{2019}re back").as_deref(), Some("you"));
    assert_eq!(by("the user's answer on the merge").as_deref(), Some("the user"));
    assert_eq!(by("its person's word").as_deref(), Some("its person"));
    assert_eq!(by("youth soccer results; layout of the yourt").as_deref(), None);
    assert_eq!(by("the gate on f60f3ed18, then the hosted runs").as_deref(), None);
    assert_eq!(by("the users list rebuild").as_deref(), None);
}
