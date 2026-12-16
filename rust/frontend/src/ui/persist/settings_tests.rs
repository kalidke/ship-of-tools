    use super::*;

    fn slots_of(columns: &[Column]) -> Vec<Slot> {
        columns.iter().map(|c| c.slot).collect()
    }

    fn widths_of(columns: &[Column]) -> Vec<f32> {
        columns.iter().map(|c| c.width).collect()
    }

    #[test]
    fn wide_preview_hands_llm_width_to_preview() {
        let p = LayoutPreset::default_ultrawide().wide_preview();
        assert_eq!(slots_of(&p.columns), vec![Slot::Nav, Slot::Preview]);
        // Nav keeps its width; Preview absorbs the Llm share.
        assert!((p.columns[0].width - 0.167).abs() < 1e-3);
        assert!((p.columns[1].width - 0.833).abs() < 1e-3);
        let sum: f32 = widths_of(&p.columns).iter().sum();
        assert!((sum - 1.0).abs() < 1e-3, "widths must still sum to ~1.0");
        // Drawer config rides along untouched.
        assert_eq!(p.drawer, Some(Slot::Repl));
    }

    #[test]
    fn wide_preview_is_identity_without_llm_column() {
        let p = LayoutPreset::default_portrait().wide_preview();
        assert_eq!(slots_of(&p.columns), vec![Slot::Nav, Slot::Preview]);
        assert_eq!(p.columns, LayoutPreset::default_portrait().columns);
    }

    #[test]
    fn defaults_are_auto_with_three_columns_each_preset() {
        let s = Settings::default();
        assert_eq!(s.preset, PresetMode::Auto);
        assert_eq!(
            slots_of(&s.ultrawide.columns),
            vec![Slot::Nav, Slot::Preview, Slot::Llm]
        );
        assert_eq!(s.ultrawide.columns.len(), 3);
        let sum: f32 = widths_of(&s.ultrawide.columns).iter().sum();
        assert!((sum - 1.0).abs() < 1e-3, "widths must sum to ~1.0");
    }

    #[test]
    fn auto_resolves_by_aspect() {
        let s = Settings::default();
        // 32:9 / 21:9 → ultrawide.
        assert_eq!(s.resolve_preset(2.4).columns, s.ultrawide.columns);
        // 16:10 → laptop.
        assert_eq!(s.resolve_preset(1.6).columns, s.laptop.columns);
        // 4:3 → portrait.
        assert_eq!(s.resolve_preset(1.33).columns, s.portrait.columns);
    }

    #[test]
    fn explicit_preset_ignores_aspect() {
        let mut s = Settings::default();
        s.preset = PresetMode::Laptop;
        assert_eq!(s.resolve_preset(3.0).columns, s.laptop.columns);
    }

    #[test]
    fn parse_columns_accepts_named_slots() {
        assert_eq!(
            parse_columns("nav,preview,llm"),
            Some(vec![Slot::Nav, Slot::Preview, Slot::Llm])
        );
        assert_eq!(parse_columns("NAV, PREVIEW"), Some(vec![Slot::Nav, Slot::Preview]));
    }

    #[test]
    fn parse_columns_rejects_duplicates_and_unknown() {
        assert!(parse_columns("nav,nav").is_none());
        assert!(parse_columns("nav,unknown,llm").is_none());
        assert!(parse_columns("").is_none());
    }

    #[test]
    fn parse_widths_renormalizes_to_one() {
        let ws = parse_widths("0.167,0.333,0.5").unwrap();
        let sum: f32 = ws.iter().sum();
        assert!((sum - 1.0).abs() < 1e-4);
        // Even if the user writes integers, fractions are derived.
        let ws = parse_widths("1,2,3").unwrap();
        let sum: f32 = ws.iter().sum();
        assert!((sum - 1.0).abs() < 1e-4);
        assert!((ws[2] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn parse_widths_rejects_zeros_and_negatives() {
        assert!(parse_widths("0,1").is_none());
        assert!(parse_widths("-0.5,0.5").is_none());
    }

    #[test]
    fn merge_overrides_preset_and_subsection() {
        let mut s = Settings::default();
        s.merge_text(
            "[layout]\npreset = \"laptop\"\n\n[layout.laptop]\ncolumns = \"nav,llm\"\nwidths = \"0.25,0.75\"\ndrawer = \"none\"\n",
        );
        assert_eq!(s.preset, PresetMode::Laptop);
        assert_eq!(slots_of(&s.laptop.columns), vec![Slot::Nav, Slot::Llm]);
        assert!((s.laptop.columns[0].width - 0.25).abs() < 1e-3);
        assert!(s.laptop.drawer.is_none());
    }

    #[test]
    fn repl_auto_open_drawer_defaults_true_and_parses() {
        assert!(Settings::default().repl_auto_open_drawer_on_run);
        let mut s = Settings::default();
        s.merge_text("[repl]\nauto_open_drawer_on_run = false\n");
        assert!(!s.repl_auto_open_drawer_on_run);
        s.merge_text("[repl]\nauto_open_drawer_on_run = \"on\"\n");
        assert!(s.repl_auto_open_drawer_on_run);
        // Garbage value leaves the prior setting untouched.
        s.merge_text("[repl]\nauto_open_drawer_on_run = banana\n");
        assert!(s.repl_auto_open_drawer_on_run);
    }

    #[test]
    fn gpu_power_preference_defaults_low_and_parses() {
        // The default is what keeps the dGPU asleep on hybrid laptops —
        // regressing it silently costs battery, so pin it.
        assert_eq!(
            Settings::default().gpu_power_preference,
            GpuPowerPreference::Low
        );
        let mut s = Settings::default();
        s.merge_text("[gpu]\npower_preference = \"high\"\n");
        assert_eq!(s.gpu_power_preference, GpuPowerPreference::High);
        s.merge_text("[gpu]\npower_preference = \"low\"\n");
        assert_eq!(s.gpu_power_preference, GpuPowerPreference::Low);
        // wgpu's own spellings work, and case is ignored.
        s.merge_text("[gpu]\npower_preference = \"HighPerformance\"\n");
        assert_eq!(s.gpu_power_preference, GpuPowerPreference::High);
        s.merge_text("[gpu]\npower_preference = \"low_power\"\n");
        assert_eq!(s.gpu_power_preference, GpuPowerPreference::Low);
        // Garbage leaves the prior value untouched.
        s.merge_text("[gpu]\npower_preference = banana\n");
        assert_eq!(s.gpu_power_preference, GpuPowerPreference::Low);
    }

    #[test]
    fn chat_name_is_unset_until_a_non_blank_name_is_given() {
        let mut s = Settings::default();
        assert_eq!(s.chat_name, None);
        s.merge_text("[chat]\nname = \"Ada\"\n");
        assert_eq!(s.chat_name.as_deref(), Some("Ada"));
        s.merge_text("[chat]\nname = \" Ada L \"\n");
        assert_eq!(s.chat_name.as_deref(), Some("Ada L"), "the quoted name is trimmed");
        s.merge_text("[chat]\nname = \"  \"\n");
        assert_eq!(s.chat_name, None, "a blank name is no name");
    }

    #[test]
    fn fullscreen_vsync_pin_defaults_false_and_parses() {
        // Default false — most panels are fixed-refresh; #15's
        // steady-redraw guard stays off until someone opts in on a
        // VRR/OLED panel that pumps brightness in borderless fullscreen.
        assert!(!Settings::default().fullscreen_vsync_pin);
        let mut s = Settings::default();
        s.merge_text("[display]\nfullscreen_vsync_pin = true\n");
        assert!(s.fullscreen_vsync_pin);
        s.merge_text("[display]\nfullscreen_vsync_pin = false\n");
        assert!(!s.fullscreen_vsync_pin);
    }

    #[test]
    fn smooth_scroll_ms_is_read_and_zero_moves_at_once() {
        assert_eq!(Settings::default().smooth_scroll_ms, 150);
        let mut s = Settings::default();
        s.merge_text("[display]\nsmooth_scroll_ms = 400\n");
        assert_eq!(s.smooth_scroll_ms, 400);
        s.merge_text("[display]\nsmooth_scroll_ms = 1000\n");
        assert_eq!(s.smooth_scroll_ms, 1000, "the bound is inclusive");
        s.merge_text("[display]\nsmooth_scroll_ms = 1001\n");
        assert_eq!(s.smooth_scroll_ms, 1000, "past the bound keeps what was set");
        s.merge_text("[display]\nsmooth_scroll_ms = fast\n");
        assert_eq!(s.smooth_scroll_ms, 1000, "garbage keeps what was set");
        s.merge_text("[display]\nsmooth_scroll_ms = 0\n");
        assert_eq!(s.smooth_scroll_ms, 0);
        let mut m = crate::ui::motion::ScrollMotion::default();
        let length = std::time::Duration::from_millis(s.smooth_scroll_ms);
        assert_eq!(m.ask(5.0, std::time::Instant::now(), length), 5.0, "zero applies the ask at the event");
        assert!(!m.moving());
    }

    #[test]
    fn a_harness_instance_asks_with_zero() {
        let s = Settings::default();
        assert_eq!(s.clone().for_harness(false).smooth_scroll_ms, 150);
        assert_eq!(s.for_harness(true).smooth_scroll_ms, 0);
    }

    #[test]
    fn merge_keeps_defaults_on_garbage() {
        let mut s = Settings::default();
        let before = s.ultrawide.columns.clone();
        s.merge_text("[layout.ultrawide]\nwidths = \"banana,1\"\n");
        assert_eq!(s.ultrawide.columns, before);
    }

    #[test]
    fn merge_applies_the_width_rule_to_each_preset() {
        // Each preset's keys go through apply_preset_keys in merge_text, so a
        // count that does not match the columns splits them equally in all three.
        let mut s = Settings::default();
        s.merge_text(
            "[layout.ultrawide]\nwidths = \"0.5,0.5\"\n\
             [layout.laptop]\ncolumns = \"nav,llm\"\nwidths = \"0.2,0.3,0.5\"\n\
             [layout.portrait]\ncolumns = \"nav,preview,llm\"\n",
        );
        assert_eq!(widths_of(&s.ultrawide.columns), vec![1.0 / 3.0; 3]);
        assert_eq!(widths_of(&s.laptop.columns), vec![0.5, 0.5]);
        assert_eq!(widths_of(&s.portrait.columns), vec![1.0 / 3.0; 3]);
    }

    #[test]
    fn merge_clamps_drawer_height() {
        let mut s = Settings::default();
        s.merge_text("[layout.laptop]\ndrawer_height = \"0.99\"\n");
        assert!((s.laptop.drawer_height - DRAWER_MAX).abs() < 1e-3);
        s.merge_text("[layout.laptop]\ndrawer_height = \"0.01\"\n");
        assert!((s.laptop.drawer_height - DRAWER_MIN).abs() < 1e-3);
    }

    #[test]
    fn comments_and_blank_lines_skipped() {
        let mut s = Settings::default();
        s.merge_text(
            "# header comment\n\n[layout]\n# inline note\npreset = \"ultrawide\"  # trailing\n",
        );
        assert_eq!(s.preset, PresetMode::Ultrawide);
    }

    #[test]
    fn terminal_shell_defaults_none_and_parses() {
        // Default is None (auto-resolve).
        assert!(Settings::default().terminal_shell.is_none());

        // Explicit shell is stored.
        let mut s = Settings::default();
        s.merge_text("[terminal]\nshell = \"/usr/bin/fish\"\n");
        assert_eq!(s.terminal_shell.as_deref(), Some("/usr/bin/fish"));

        // Quoted value with double-quotes.
        let mut s = Settings::default();
        s.merge_text("[terminal]\nshell = \"pwsh.exe\"\n");
        assert_eq!(s.terminal_shell.as_deref(), Some("pwsh.exe"));

        // Empty string clears to None.
        let mut s = Settings::default();
        s.merge_text("[terminal]\nshell = \"\"\n");
        assert!(s.terminal_shell.is_none());
    }

    #[test]
    fn downloads_dir_defaults_none_and_parses() {
        // Default is None (resolve via the OS download dir at use time).
        assert!(Settings::default().downloads_dir.is_none());

        // Explicit dir is stored verbatim.
        let mut s = Settings::default();
        s.merge_text("[downloads]\ndir = \"/home/me/dl\"\n");
        assert_eq!(s.downloads_dir, Some(PathBuf::from("/home/me/dl")));

        // Empty string clears to None.
        let mut s = Settings::default();
        s.merge_text("[downloads]\ndir = \"\"\n");
        assert!(s.downloads_dir.is_none());
    }

    #[test]
    fn download_dir_prefers_configured_then_falls_back() {
        // Configured dir wins outright.
        let mut s = Settings::default();
        s.merge_text("[downloads]\ndir = \"/tmp/sot-dl\"\n");
        assert_eq!(s.download_dir(), PathBuf::from("/tmp/sot-dl"));

        // Unconfigured falls back to *some* absolute dir (OS download dir or
        // $HOME/Downloads); on a headless CI box without either it lands on
        // cwd ("."). Just assert it never panics and returns non-empty.
        let s = Settings::default();
        let resolved = s.download_dir();
        assert!(!resolved.as_os_str().is_empty());
    }

    #[test]
    fn load_layered_reads_the_file_sot_settings_names() {
        struct Restore(Option<std::ffi::OsString>);
        impl Drop for Restore {
            fn drop(&mut self) {
                match self.0.take() {
                    Some(v) => std::env::set_var("SOT_SETTINGS", v),
                    None => std::env::remove_var("SOT_SETTINGS"),
                }
            }
        }
        let _restore = Restore(std::env::var_os("SOT_SETTINGS"));
        let dir = std::env::temp_dir().join(format!("sot-settings-pin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.toml");
        std::fs::write(&file, "[font]\nscale = 2.37\n").unwrap();

        std::env::set_var("SOT_SETTINGS", &file);
        assert_eq!(Settings::load_layered().font_scale, Some(2.37));

        // A variable naming a missing file falls through to the later sources.
        std::env::set_var("SOT_SETTINGS", dir.join("missing.toml"));
        assert_ne!(Settings::load_layered().font_scale, Some(2.37));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The daemon's `[trust]` section shares the file; the window loads its own sections from it.
    #[test]
    fn a_file_holding_trust_and_chat_loads_the_chat_name() {
        let mut s = Settings::default();
        s.merge_text("[trust]\nroot_prefix = \"/work\"\n\n[chat]\nname = \"Ada\"\n");
        assert_eq!(s.chat_name.as_deref(), Some("Ada"));
    }

    /// Input class -> result of `strip_quotes`; the keybindings reader pins the same table.
    #[test]
    fn strip_quotes_table() {
        let table: &[(&str, &str)] = &[
            ("a", "a"),
            ("\"a\"", "a"),
            ("'a'", "a"),
            (" \"a\" ", "a"),
            (" a ", "a"),
            ("\"a'", "\"a'"),
            ("'a\"", "'a\""),
            ("\"", "\""),
            ("'", "'"),
            ("\"a\"b\"", "a\"b"),
            ("''x''", "'x'"),
            ("", ""),
            ("  ", ""),
            ("\"\"", ""),
            ("''", ""),
        ];
        for (input, want) in table {
            assert_eq!(strip_quotes(input), *want, "strip_quotes({input:?})");
            // The reader's path: `[sessions] new_session_root = <input>`.
            let mut s = Settings::default();
            s.merge_text(&format!("[sessions]\nnew_session_root = {input}\n"));
            let want_root = if want.trim().is_empty() { None } else { Some(want.trim().to_string()) };
            assert_eq!(s.new_session_root, want_root, "merge_text({input:?})");
        }
    }

    #[test]
    fn quoted_hash_is_data_in_every_supported_setting() {
        let mut s = Settings::default();
        s.merge_text(concat!(
            "[downloads]\ndir = \"/data/#42/dl\" # keep the first\n",
            "[sessions]\nnew_session_root = '/work/#root' # and the second\n",
            "[terminal]\nshell = \"C:\\tools\\sh#\" # and the third\n",
        ));
        assert_eq!(s.downloads_dir, Some(PathBuf::from("/data/#42/dl")));
        assert_eq!(s.new_session_root.as_deref(), Some("/work/#root"));
        assert_eq!(s.terminal_shell.as_deref(), Some("C:\\tools\\sh#"));

        // An escaped double quote does not end the string, so the hash after it is still data.
        let mut s = Settings::default();
        s.merge_text("[downloads]\ndir = \"/a\\\"#b\" # comment\n");
        assert_eq!(s.downloads_dir, Some(PathBuf::from("/a\\\"#b")));

        // A bare comment line, a comment after a bare value and an empty value stay what they were.
        let mut s = Settings::default();
        s.merge_text("# [downloads]\n[terminal]\n# shell = \"x\"\nshell = pwsh.exe # bare\n");
        assert_eq!(s.terminal_shell.as_deref(), Some("pwsh.exe"));
        s.merge_text("[terminal]\nshell = \"\" # unset\n");
        assert!(s.terminal_shell.is_none());
        s.merge_text("[terminal]\nshell = # nothing\n");
        assert!(s.terminal_shell.is_none());
    }

    #[test]
    fn widths_count_mismatch_splits_the_columns_equally() {
        // Two widths for the three default ultrawide columns: no column keeps a built-in share, every one gets an equal third.
        let mut s = Settings::default();
        s.merge_text("[layout.ultrawide]\nwidths = \"0.5,0.5\"\n");
        assert_eq!(slots_of(&s.ultrawide.columns), vec![Slot::Nav, Slot::Preview, Slot::Llm]);
        for w in widths_of(&s.ultrawide.columns) {
            assert!((w - 1.0 / 3.0).abs() < 1e-4, "width {w} is not an equal third");
        }
    }

    #[test]
    fn columns_reorder_keeps_the_widths_by_position() {
        // A columns-only key with the same count keeps the preset's widths by position.
        let mut s = Settings::default();
        s.merge_text("[layout.ultrawide]\ncolumns = \"llm,nav,preview\"\n");
        assert_eq!(slots_of(&s.ultrawide.columns), vec![Slot::Llm, Slot::Nav, Slot::Preview]);
        for (got, want) in widths_of(&s.ultrawide.columns).iter().zip([0.167, 0.333, 0.5]) {
            assert!((got - want).abs() < 1e-3, "width {got} is not {want}");
        }
    }

    #[test]
    fn file_format_on_disk_still_parses() {
        // The format a user has on disk: two comma lists, the widths summing to one, and a drawer of none.
        let mut s = Settings::default();
        s.merge_text("[layout.ultrawide]\ncolumns = \"nav,preview,llm\"\nwidths = \"0.2,0.3,0.5\"\ndrawer = \"none\"\n");
        assert_eq!(slots_of(&s.ultrawide.columns), vec![Slot::Nav, Slot::Preview, Slot::Llm]);
        for (got, want) in widths_of(&s.ultrawide.columns).iter().zip([0.2, 0.3, 0.5]) {
            assert!((got - want).abs() < 1e-4, "width {got} is not {want}");
        }
        assert_eq!(s.ultrawide.drawer, None);
    }

    #[test]
    fn widths_apply_to_the_file_columns_whatever_the_key_order() {
        // The file's widths go with the file's columns, even when the widths key comes first.
        let mut s = Settings::default();
        s.merge_text("[layout.laptop]\nwidths = \"0.5,0.5\"\ncolumns = \"nav,llm\"\n");
        assert_eq!(slots_of(&s.laptop.columns), vec![Slot::Nav, Slot::Llm]);
        assert!((s.laptop.columns[0].width - 0.5).abs() < 1e-4);
        assert!((s.laptop.columns[1].width - 0.5).abs() < 1e-4);
    }

    #[test]
    fn the_shared_right_goes_only_to_the_home_page_the_settings_name() {
        let mut s = Settings::default();
        assert!(!s.grants_shared_to("/home/u/home/index.html"), "unset: no page gets it");
        s.merge_text("[home]\npage = \"/home/u/home/index.html\"\n");
        assert!(s.grants_shared_to("/home/u/home/index.html"));
        assert!(!s.grants_shared_to("/home/u/project/decision.html"), "a session's page is not the home page");
        assert!(!s.grants_shared_to("/home/u/home/../project/decision.html"));
        assert!(!s.grants_shared_to(""));
        // A relative path or a blank one never names a page; a drive-letter path does, as the daemon takes it.
        let mut relative = Settings::default();
        relative.merge_text("[home]\npage = \"home/index.html\"\n");
        assert!(relative.home_page.is_none());
        assert!(!relative.grants_shared_to("home/index.html"));
        s.merge_text("[home]\npage = \"\"\n");
        assert!(s.home_page.is_none(), "blank unsets it");
        s.merge_text("[home]\npage = \"C:\\Users\\u\\home\\index.html\"\n");
        assert_eq!(s.home_page.as_deref(), Some("C:\\Users\\u\\home\\index.html"));
    }
