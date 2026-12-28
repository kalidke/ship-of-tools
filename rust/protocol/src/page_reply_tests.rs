use super::*;

#[test]
fn hostile_text_is_refused_and_plain_text_is_marked() {
    for text in ["", "   ", "a\nb", "a\rb", "\u{1b}[201~x", "\u{1b}", "\u{3}", "\u{7f}", "\u{85}",
        "\u{2028}", "\u{2029}", "\u{202e}", "\u{2066}", "\u{200b}", "\u{feff}", "\u{61c}"] {
        assert!(line(text).is_err(), "accepted {text:?}");
    }
    // Every member of each forbidden range, including C0, DEL and C1.
    for code in (0..=0x1f).chain(0x7f..=0x9f).chain(0x200b..=0x200f).chain(0x2028..=0x202e)
        .chain(0x2060..=0x2069).chain(0xfff9..=0xfffb).chain([0x061c, 0xfeff, 0xfffe, 0xffff])
        // drawn as nothing: the last range spells any ASCII text unseen
        .chain([0xad, 0x34f, 0x115f, 0x1160, 0x17b4, 0x17b5, 0x180e, 0x206a, 0x2800, 0x3164, 0xffa0, 0x1bca0, 0x1d173]).chain(0xe0000..=0xe0fff) {
        // U+202F is intentionally outside the ranges above.
        let c = char::from_u32(code).unwrap();
        let error = line(&format!("a{c}b")).expect_err("unsafe character");
        assert!(error.to_string().contains(&format!("U+{code:04X}")));
        assert!(check_line(&format!("[sot-page] a{c}b")).is_err());
    }
    assert!(line(&"a".repeat(513)).is_err());
    assert!(line(&"é".repeat(257)).is_err(), "the limit counts bytes");
    for (text, want) in [
        ("(a) approve — merge it", "[sot-page] (a) approve — merge it"),
        ("/clear", "[sot-page] /clear"), ("  ok  ", "[sot-page] ok"),
        ("!echo", "[sot-page] !echo"), ("#remember", "[sot-page] #remember"),
        // an emoji's mark of its look is left out, and the emoji is there
        ("yes \u{2714}\u{fe0f}", "[sot-page] yes \u{2714}"),
    ] {
        assert_eq!(line(text).unwrap(), want);
        assert!(check_line(want).is_ok());
    }
    for text in ["a".repeat(512), "é".repeat(256)] {
        assert!(check_line(&line(&text).unwrap()).is_ok());
    }
    for offered in ["[sot-page] \u{2714}\u{fe0f}", "approve", "[sot-page] ", "[sot-page]  ok", "[sot-page] ok ", "[sot-page] a\nb"] {
        assert!(check_line(offered).is_err(), "accepted {offered:?}");
    }
}
