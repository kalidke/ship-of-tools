use super::*;

fn record() -> ChatRecord {
    ChatRecord { workspace: "W1".into(), origin: Origin::Drawer, ..ChatRecord::fixture() }
}

#[test]
fn a_timestamp_has_exactly_six_fraction_digits() {
    assert!(Ts::parse("1700000000.123456").is_ok());
    assert!(Ts::parse("0.000000").is_ok());
    for bad in [
        "",
        ".",
        "1700000000",
        "1700000000.",
        "1700000000.12345",
        "1700000000.1234567",
        "1700000000.7309489999",
        ".123456",
        "17x0.123456",
        "1700000000.12345a",
        "-1.123456",
        "1.2.123456",
        " 1.123456",
        "1.123456\n",
        "123456789012345678901.123456",
        "1７.123456",
    ] {
        assert!(Ts::parse(bad).is_err(), "{bad:?} must be refused");
    }
}

#[test]
fn a_bad_timestamp_in_json_is_refused() {
    assert!(serde_json::from_str::<Ts>("\"1700000000.1234567\"").is_err());
    assert!(serde_json::from_str::<Ts>("1700000000.123456").is_err());
    assert_eq!(
        serde_json::from_str::<Ts>("\"1700000000.123456\"")
            .unwrap()
            .as_str(),
        "1700000000.123456"
    );
}

#[test]
fn the_record_wire_shape_is_stable() {
    let mut r = record();
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        r#"{"workspace":"W1","channel":"C1","ts":"1700000000.000100","thread_ts":"1700000000.000100","author":{"id":"U1","name":"Ada"},"origin":"drawer","text":"hi","reply_count":0,"files":[]}"#
    );
    r.truncated = true;
    r.limited = true;
    r.omitted = true;
    r.files_omitted = 2;
    r.edited = true;
    r.names = vec![ChatName { id: "U2".into(), name: "Grace".into() }];
    r.latest_reply = Some(Ts::parse("1700000001.000000").unwrap());
    r.files.push(ChatFile {
        id: "F1".into(),
        name: "a.png".into(),
        mime: "image/png".into(),
        bytes: Some(7),
        thumbnail: true,
    });
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        r#"{"workspace":"W1","channel":"C1","ts":"1700000000.000100","thread_ts":"1700000000.000100","author":{"id":"U1","name":"Ada"},"origin":"drawer","text":"hi","truncated":true,"reply_count":0,"files":[{"id":"F1","name":"a.png","mime":"image/png","bytes":7,"thumbnail":true}],"latest_reply":"1700000001.000000","limited":true,"omitted":true,"files_omitted":2,"edited":true,"names":[{"id":"U2","name":"Grace"}]}"#
    );
}

#[test]
fn a_record_round_trips_and_an_older_shape_without_the_optional_fields_parses() {
    let mut r = record();
    r.truncated = true;
    r.latest_reply = Some(Ts::parse("1700000001.000000").unwrap());
    let back: ChatRecord = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(back, r);
    let bare = r#"{"workspace":"W1","channel":"C1","ts":"1.000001","thread_ts":"1.000001","author":{"id":"U1","name":""},"origin":"bot","text":"","reply_count":3,"files":[]}"#;
    let parsed: ChatRecord = serde_json::from_str(bare).unwrap();
    assert!(!parsed.truncated && !parsed.limited && !parsed.omitted && parsed.names.is_empty());
    assert_eq!((parsed.files_omitted, parsed.latest_reply), (0, None));
    assert_eq!(parsed.origin, Origin::Bot);
}

fn decode(r: &ChatRecord) -> Result<ChatRecord, serde_json::Error> {
    serde_json::from_str(&serde_json::to_string(r).unwrap())
}

fn a_file() -> ChatFile {
    ChatFile { id: "F1".into(), name: "a".into(), mime: "image/png".into(), bytes: None, thumbnail: false }
}

#[test]
fn a_record_is_bounded_at_decode() {
    let ok = |f: &dyn Fn(&mut ChatRecord)| {
        let mut r = record();
        f(&mut r);
        decode(&r).is_ok()
    };
    assert!(ok(&|r| r.text = "t".repeat(MAX_TEXT)));
    assert!(!ok(&|r| r.text = "t".repeat(MAX_TEXT + 1)));
    assert!(ok(&|r| r.channel = "c".repeat(MAX_ID)));
    assert!(!ok(&|r| r.channel = "c".repeat(MAX_ID + 1)));
    assert!(!ok(&|r| r.workspace = "w".repeat(MAX_ID + 1)));
    assert!(!ok(&|r| r.author.id = "u".repeat(MAX_ID + 1)));
    assert!(!ok(&|r| r.author.name = "n".repeat(MAX_NAME + 1)));
    assert!(ok(&|r| r.files = vec![a_file(); MAX_FILES]));
    assert!(!ok(&|r| r.files = vec![a_file(); MAX_FILES + 1]));
    assert!(!ok(&|r| r.files = vec![ChatFile { id: "i".repeat(MAX_ID + 1), ..a_file() }]));
    assert!(!ok(&|r| r.files = vec![ChatFile { name: "n".repeat(MAX_FILENAME + 1), ..a_file() }]));
    assert!(!ok(&|r| r.files = vec![ChatFile { mime: "m".repeat(MAX_MIME + 1), ..a_file() }]));
}

fn text(s: &str) -> TextSegment {
    TextSegment::Text(s.into())
}

fn markup(s: &str) -> TextSegment {
    TextSegment::Markup(s.into())
}

#[test]
fn slack_text_decodes_entities_once_delimited_and_escape_inverts_it() {
    assert_eq!(text_segments("if a &lt; b &amp;&amp; c &gt; d"), [text("if a < b && c > d")]);
    assert_eq!(text_segments("&lt;@U1&gt; <@U1>"), [text("<@U1> "), markup("<@U1>")]);
    assert_eq!(
        text_segments("<https://x?a=1&amp;b=2|a &amp; b>"),
        [markup("<https://x?a=1&b=2|a & b>")]
    );
    assert_eq!(text_segments("hi <@U12"), [text("hi "), markup("<@U12")]);
    assert_eq!(text_segments("&amp;lt;"), [text("&lt;")]);
    assert_eq!(text_segments("&nbsp; &"), [text("&nbsp; &")]);
    assert_eq!(text_segments("<@U1><@U2>x"), [markup("<@U1>"), markup("<@U2>"), text("x")]);
    assert!(text_segments("").is_empty());

    assert_eq!(escape_text("<&>"), "&lt;&amp;&gt;");
    for s in ["&lt;", "&gt;", "<&>", "<@U1>", "", "a & b < c > d", "&amp;lt;"] {
        let segments = text_segments(&escape_text(s));
        assert!(segments.iter().all(|g| matches!(g, TextSegment::Text(_))), "{s:?}");
        let joined: String = segments
            .iter()
            .map(|g| match g {
                TextSegment::Text(t) | TextSegment::Markup(t) => t.as_str(),
            })
            .collect();
        assert_eq!(joined, s);
    }

    assert!(post_text_fits(&"&".repeat(1638)));
    assert!(!post_text_fits(&"&".repeat(1639)));
    assert!(post_text_fits(&"a".repeat(8192)));
    assert!(!post_text_fits(&"a".repeat(8193)));
    assert!(!post_text_fits(&format!("{}a", "\u{e9}".repeat(4096))));
}

#[test]
fn an_edited_flag_is_additive() {
    let r = record();
    let key = |r: &ChatRecord| serde_json::to_value(r).unwrap().get("edited").cloned();
    assert_eq!(key(&r), None);
    assert!(!r.edited);
    let mut v = serde_json::to_value(&r).unwrap();
    v["edited"] = true.into();
    let parsed: ChatRecord = serde_json::from_value(v).unwrap();
    assert_eq!(key(&parsed), Some(true.into()));
    assert!(parsed.edited);
    // An older peer's record has no key and reads as not edited; a key of another type is refused.
    assert_eq!(key(&decode(&r).unwrap()), None);
    let mut v = serde_json::to_value(&r).unwrap();
    v["edited"] = "yes".into();
    assert!(serde_json::from_value::<ChatRecord>(v).is_err());
    // A newer peer's record carries a key this one does not know: it is ignored, so an older window reads a newer daemon.
    let mut v = serde_json::to_value(&r).unwrap();
    v["zz"] = 1.into();
    assert_eq!(serde_json::from_value::<ChatRecord>(v).unwrap(), r);
}

#[test]
fn a_records_names_are_bounded_at_decode() {
    let name = |id: &str, name: &str| ChatName { id: id.into(), name: name.into() };
    let with = |names: Vec<ChatName>| decode(&ChatRecord { names, ..record() });
    // Absent parses, and is left out of the encoding; the bound is 16 entries, the seventeenth refused.
    assert!(!serde_json::to_string(&record()).unwrap().contains("names"));
    assert!(with(Vec::new()).is_ok());
    assert!(with((0..MAX_MENTIONS).map(|i| name(&format!("U{i}"), "n")).collect()).is_ok());
    assert!(with((0..=MAX_MENTIONS).map(|i| name(&format!("U{i}"), "n")).collect()).is_err());
    // An id is `is_id`: a bad character, empty and too long are refused; a name may be 160 bytes and no more.
    assert!(with(vec![name(&"u".repeat(MAX_ID), "n")]).is_ok());
    for bad in ["", "U 1", "U<1>", "U1|x", &"u".repeat(MAX_ID + 1)] {
        assert!(with(vec![name(bad, "n")]).is_err(), "id {bad:?} must be refused");
    }
    assert!(with(vec![name("U1", &"n".repeat(MAX_NAME))]).is_ok());
    assert!(with(vec![name("U1", &"n".repeat(MAX_NAME + 1))]).is_err());
}

/// Percent-decodes `s`: every `%XX` is one byte.
fn unescaped(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// The user scopes are exactly the six the person's own token needs (two to post and share files, two to read
/// the person's read marker of a channel, two that of a thread); the bot scopes, events and settings are the ones the test below pins.
#[test]
fn the_manifest_asks_to_post_and_share_files_as_the_installer() {
    let m: serde_json::Value = serde_json::from_str(&slack_app_manifest("Ship of Tools (lab-user)")).unwrap();
    let user: Vec<&str> = m["oauth_config"]["scopes"]["user"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    assert_eq!(user, ["chat:write", "files:write", "channels:read", "groups:read", "channels:history", "groups:history"]);
    assert_eq!(m["oauth_config"]["scopes"].as_object().unwrap().len(), 2, "the bot and the user scopes, nothing else");
}

/// A scalar or a list of the manifest, by its path of keys: `oauth_config.scopes.user` is a list, `settings.socket_mode_enabled` one value.
type Flat = std::collections::BTreeMap<String, Vec<String>>;

/// The manifest's JSON in the form `flat_yaml` reads the manual's copy to.
fn flat_json(v: &serde_json::Value, path: &str, out: &mut Flat) {
    match v {
        serde_json::Value::Object(m) => m.iter().for_each(|(k, v)| flat_json(v, &if path.is_empty() { k.clone() } else { format!("{path}.{k}") }, out)),
        serde_json::Value::Array(a) => {
            out.insert(path.into(), a.iter().map(|x| x.as_str().unwrap().to_string()).collect());
        }
        scalar => {
            out.insert(path.into(), vec![scalar.as_str().map_or_else(|| scalar.to_string(), str::to_string)]);
        }
    }
}

/// The manual's copy of the manifest, the YAML subset it is written in (nested keys, `key: value`, `- item`), by path.
fn flat_yaml(block: &str) -> Flat {
    let (mut out, mut keys): (Flat, Vec<(usize, String)>) = (Flat::new(), Vec::new());
    for line in block.lines().filter(|l| !l.trim().is_empty()) {
        let indent = line.len() - line.trim_start().len();
        let text = line.trim();
        // A key closes the keys at its own indent and deeper; a list item, which sits under its key, only the deeper ones.
        let item = text.starts_with("- ");
        while keys.last().is_some_and(|(i, _)| if item { *i > indent } else { *i >= indent }) {
            keys.pop();
        }
        let path = |k: &str| keys.iter().map(|(_, k)| k.as_str()).chain([k]).collect::<Vec<_>>().join(".");
        if let Some(entry) = text.strip_prefix("- ") {
            let at = keys.iter().map(|(_, k)| k.as_str()).collect::<Vec<_>>().join(".");
            out.entry(at).or_default().push(entry.to_string());
        } else if let Some((key, value)) = text.split_once(':') {
            match value.trim() {
                "" => keys.push((indent, key.to_string())),
                value => {
                    out.insert(path(key), vec![value.to_string()]);
                }
            }
        }
    }
    out
}

/// The copy of the manifest the manual gives for making the app by hand is the manifest `slack_app_manifest` writes, every
/// scope, event and setting, so a scope added in one and not the other is red.
#[test]
fn the_manuals_manifest_is_the_apps() {
    let manual = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/src/guide/chat-setup.md")).replace("\r\n", "\n");
    let block = manual.split_once("```yaml\n").expect("the manual's manifest").1.split_once("```").unwrap().0;
    let made: serde_json::Value = serde_json::from_str(&slack_app_manifest("Ship of Tools (lab-user)")).unwrap();
    let mut app = Flat::new();
    flat_json(&made, "", &mut app);
    assert_eq!(flat_yaml(block), app);
}

#[test]
fn the_manifest_has_socket_mode_on_rotation_off_and_its_url_decodes_to_it() {
    let manifest = slack_app_manifest("Ship of Tools (lab-user)");
    let m: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(m["settings"]["socket_mode_enabled"], true);
    assert_eq!(m["settings"]["token_rotation_enabled"], false);
    assert_eq!(m["settings"]["org_deploy_enabled"], false);
    assert_eq!(m["display_information"]["name"], "Ship of Tools (lab-user)");
    assert_eq!(m["features"]["bot_user"]["display_name"], "Ship of Tools (lab-user)");
    let scopes: Vec<&str> = m["oauth_config"]["scopes"]["bot"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    for want in [
        "channels:history",
        "channels:read",
        "channels:join",
        "groups:history",
        "groups:read",
        "users:read",
        "chat:write",
        "chat:write.customize",
        "files:read",
        "files:write",
    ] {
        assert!(scopes.contains(&want), "the bot scope {want} is missing");
    }
    assert_eq!(scopes.len(), 10, "no scope beyond the ones named");
    let events: Vec<&str> = m["settings"]["event_subscriptions"]["bot_events"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    assert_eq!(events, ["message.channels", "message.groups"]);

    let url = slack_app_url("Ship of Tools (lab-user)");
    let (head, body) = url.split_once("manifest_json=").unwrap();
    assert_eq!(head, "https://api.slack.com/apps?new_app=1&");
    assert!(body.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~%".contains(&b)), "a byte outside the unreserved set is not escaped");
    assert_eq!(unescaped(body), manifest);
}

/// D5: each person's own app is named for their login, cut to Slack's limit, and a name that needs escaping stays one
/// JSON string.
#[test]
fn the_apps_name_carries_the_login_cut_to_slacks_limit() {
    assert_eq!(slack_app_name("lab-user"), "Ship of Tools (lab-user)");
    assert_eq!(slack_app_name("  "), "Ship of Tools");
    assert_eq!(slack_app_name(""), "Ship of Tools");
    let long = slack_app_name("abcdefghijklmnopqrstuvwxyz");
    assert_eq!(long.chars().count(), MAX_APP_NAME);
    assert_eq!(long, "Ship of Tools (abcdefghijklmnopqrs)");
    // Slack counts characters, not bytes: a cut never splits one.
    assert_eq!(slack_app_name(&"é".repeat(40)).chars().count(), MAX_APP_NAME);
    let odd = slack_app_name("a\"b\nc");
    let m: serde_json::Value = serde_json::from_str(&slack_app_manifest(&odd)).unwrap();
    assert_eq!(m["display_information"]["name"], "Ship of Tools (a\"bc)");
}

#[test]
fn a_picture_is_one_of_the_four_types_exactly() {
    for mime in PICTURE_MIMES {
        assert!(ChatFile { mime: mime.into(), ..a_file() }.is_picture(), "{mime}");
    }
    for mime in ["image/bmp", "image/svg+xml", "application/pdf", "IMAGE/PNG", "image/png; x", ""] {
        assert!(!ChatFile { mime: mime.into(), ..a_file() }.is_picture(), "{mime}");
    }
}
