use super::*;

fn plain(text: &str) -> Title {
    Title { text: text.into(), keep: String::new(), how: Cut::End }
}

#[test]
fn a_cut_of_any_size_carries_the_mark_and_counts_cells() {
    assert_eq!(cut("short.jl", 20, Cut::Middle), "short.jl");
    assert_eq!(cut("exact", 5, Cut::End), "exact");
    assert_eq!(cut("abcdef", 3, Cut::End), "ab…");
    assert_eq!(cut("abcdef", 1, Cut::End), "…");
    assert_eq!(cut("abcdef", 0, Cut::End), "");
    assert_eq!(cut("abcdef", 3, Cut::Middle), "a…f");
    assert_eq!(cut("abcdef", 2, Cut::Middle), "…f");
    // the tail is favored, so a path's file extension survives
    let out = cut("src/very/long/path/MyLongModuleName.jl", 18, Cut::Middle);
    assert_eq!((out.width(), out.starts_with("src/"), out.ends_with("leName.jl")), (18, true, true), "{out:?}");
    // a double-width glyph that does not fit is left whole out, never half in
    for room in 1..12 {
        for how in [Cut::End, Cut::Middle] {
            let out = cut("ファイル名の例.md", room, how);
            assert!(out.width() <= room && out.contains('…'), "{room} {how:?} {out:?}");
        }
    }
}

#[test]
fn the_pieces_claim_the_row_in_order_and_a_title_is_cut_before_it_is_dropped() {
    let hint = |room: usize| (room >= 6).then(|| "? Help".to_string());
    let f = |cells, status: Option<(&str, bool)>| fit(cells, "Chat", &plain("set up Slack"), status, hint);
    assert_eq!(f(60, None).left, " Chat · set up Slack · ? Help ");
    // a hint that does not fit whole is absent, not cut; the title is cut only when it alone does not fit
    assert_eq!(f(21, None).left, " Chat · set up Slack ");
    // a cut title is followed by a blank cell, as a whole one is
    assert_eq!(f(16, None).left, " Chat · set up… ");
    assert_eq!(f(11, None).left, " Chat ");
    // the idle status gives way to the title; a held one does not
    let idle = Some(("connected · a:b · rev 21", false));
    let held = Some(("copied chat text", true));
    let fitted = f(60, idle);
    assert_eq!(fitted.left, " Chat · set up Slack · ? Help ");
    assert_eq!(fitted.status, Some((34, " connected · a:b · rev 21 ".to_string())));
    let at40 = f(40, idle);
    assert_eq!(at40.left, " Chat · set up Slack ");
    assert!(at40.status.is_some_and(|(_, s)| s.ends_with("… ")));
    assert_eq!(f(40, held), Fitted { left: " Chat · set up Slack ".into(), status: Some((22, " copied chat text ".into())) });
    // a held word is claimed before the title, and a cell of the frame stays between them
    let at32 = f(32, held);
    assert_eq!(at32.status, Some((14, " copied chat text ".into())));
    assert!(at32.left.width() < 14 && at32.left.starts_with(" Chat · ") && at32.left.trim_end().ends_with('…'), "{at32:?}");
}

#[test]
fn a_files_end_and_its_pin_stay_or_the_title_goes() {
    let file = Title { text: "dir/some/file_name.jl".into(), keep: " · [pinned *]".into(), how: Cut::Middle };
    for cells in 6..60 {
        let f = fit(cells, "Preview", &file, None, |_| None);
        assert!(f.left.width() <= cells, "{cells}: {:?}", f.left);
        if f.left.contains(" · ") {
            assert!(f.left.contains("[pinned *]") && (f.left.contains("file_name.jl") || f.left.contains("…")), "{cells}: {:?}", f.left);
            assert!(!f.left.contains("[pinned *]") || f.left.contains('…') || f.left.contains("dir/some/file_name.jl"), "{cells}: {:?}", f.left);
        }
    }
    // a name too short to show MIN_CUT cells beside the pin is left out with it, not shown as a folder
    assert_eq!(fit(9 + 13 + 2, "Preview", &file, None, |_| None).left, " Preview ");
}
