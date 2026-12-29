use dlp_logic::{ConfigError, DlpConfig};

fn six() -> [&'static str; 6] {
    ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"]
}

#[test]
fn rejects_too_few_keywords() {
    let err = DlpConfig::new(&["only"], 0).unwrap_err();
    assert_eq!(err, ConfigError::KeywordCount { got: 1 });
}

#[test]
fn rejects_too_many_keywords() {
    let keys = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m",
    ];
    let err = DlpConfig::new(&keys, 0).unwrap_err();
    assert_eq!(err, ConfigError::KeywordCount { got: 13 });
}

#[test]
fn rejects_empty_keyword() {
    let mut keys = six();
    keys[0] = "";
    let err = DlpConfig::new(&keys, 0).unwrap_err();
    assert_eq!(err, ConfigError::EmptyKeyword { index: 0 });
}

#[test]
fn rejects_mask_outside_width() {
    let err = DlpConfig::new(&six(), 1 << 6).unwrap_err();
    assert_eq!(
        err,
        ConfigError::ReverseMask {
            mask: 64,
            keyword_count: 6
        }
    );
}

#[test]
fn parse_and_serialize_round_trip() {
    let cfg = DlpConfig::new(&six(), 21).unwrap();
    let parsed = DlpConfig::parse(&cfg.to_text()).unwrap();
    assert_eq!(cfg, parsed);
}

#[test]
fn rejects_whitespace_only_keyword() {
    let mut keys = six();
    keys[1] = "   ";
    let err = DlpConfig::new(&keys, 0).unwrap_err();
    assert_eq!(err, ConfigError::WhitespaceKeyword { index: 1 });
}

#[test]
fn rejects_keyword_line_break() {
    let mut keys = six();
    keys[3] = "del\nta";
    let err = DlpConfig::new(&keys, 0).unwrap_err();
    assert_eq!(err, ConfigError::KeywordLineBreak { index: 3 });
}

#[test]
fn debug_does_not_contain_keywords() {
    let cfg = DlpConfig::new(&six(), 21).unwrap();
    let rendered = format!("{cfg:?}");
    for keyword in six() {
        assert!(!rendered.contains(keyword));
    }
    assert!(!rendered.contains("reverse_mask"));
    assert!(!rendered.contains("21"));
}

#[test]
fn rejects_one_character_keyword() {
    let mut keys = six();
    keys[2] = "z";
    let err = DlpConfig::new(&keys, 0).unwrap_err();
    assert_eq!(err, ConfigError::ShortKeyword { index: 2 });
}

#[test]
fn parse_rejects_thirteenth_keyword_early() {
    let text = "\
reverse_mask=1
keyword=alpha
keyword=bravo
keyword=charlie
keyword=delta
keyword=echo
keyword=foxtrot
keyword=golfxx
keyword=hotelx
keyword=indiax
keyword=juliet
keyword=kiloaa
keyword=limaaa
keyword=mikeaa
";
    let err = DlpConfig::parse(text).unwrap_err();
    assert_eq!(err, ConfigError::KeywordCount { got: 13 });
}

#[test]
fn reverse_mask_error_does_not_echo_mask() {
    let err = DlpConfig::new(&six(), 64).unwrap_err();
    let text = err.to_string();
    assert!(!text.contains("64"));
    assert!(text.contains("reverse_mask"));
    assert!(text.contains("6"));
}

#[test]
fn parse_errors_do_not_echo_secret_input() {
    let keyword_line = "keyword=super-secret-value";
    let err = DlpConfig::parse("reverse_mask=not-a-mask\nkeyword=alpha\n").unwrap_err();
    let text = err.to_string();
    assert!(!text.contains("not-a-mask"));
    assert!(!text.contains("alpha"));

    let err = DlpConfig::parse(&format!(
        "reverse_mask=1\n{keyword_line}\nleaked-key=value\n"
    ))
    .unwrap_err();
    let text = err.to_string();
    assert!(!text.contains("super-secret-value"));
    assert!(!text.contains("leaked-key"));
    assert!(!text.contains("value"));

    let err = DlpConfig::parse("super-secret-value\nreverse_mask=1\n").unwrap_err();
    let text = err.to_string();
    assert!(!text.contains("super-secret-value"));
}
