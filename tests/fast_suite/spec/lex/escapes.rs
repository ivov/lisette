use syntax::lex::{Lexer, rune_codepoint, string_bytes};

#[test]
fn rune_codepoint_decodes_every_escape_the_lexer_accepts() {
    let cases = [
        ("'a'", 97),
        ("'中'", 0x4E2D),
        ("'\\a'", 7),
        ("'\\b'", 8),
        ("'\\f'", 12),
        ("'\\n'", 10),
        ("'\\r'", 13),
        ("'\\t'", 9),
        ("'\\v'", 11),
        ("'\\\\'", 92),
        ("'\\''", 39),
        ("'\\x41'", 65),
        ("'\\xFF'", 255),
        ("'\\101'", 65),
        ("'\\377'", 255),
        ("'\\u{41}'", 65),
        ("'\\u{e9}'", 233),
        ("'\\U0001F600'", 0x1F600),
    ];

    for (source, expected) in cases {
        let result = Lexer::new(source, 0).lex();
        assert!(result.errors.is_empty(), "{source} should lex cleanly");
        let inner = &source[1..source.len() - 1];
        assert_eq!(rune_codepoint(inner), Some(expected), "{source}");
    }
}

#[test]
fn string_bytes_decodes_every_escape_the_lexer_accepts() {
    let cases: [(&str, &[u8]); 17] = [
        ("\"ab\"", b"ab"),
        ("\"\\a\"", &[7]),
        ("\"\\b\"", &[8]),
        ("\"\\f\"", &[12]),
        ("\"\\n\"", b"\n"),
        ("\"\\r\"", b"\r"),
        ("\"\\t\"", b"\t"),
        ("\"\\v\"", &[11]),
        ("\"\\\\\"", b"\\"),
        ("\"\\\"\"", b"\""),
        ("\"\\x41\"", b"A"),
        ("\"\\xff\"", &[255]),
        ("\"\\101\"", b"A"),
        ("\"\\377\"", &[255]),
        ("\"\\u{41}\"", b"A"),
        ("\"\\u{e9}\"", "é".as_bytes()),
        ("\"\\U0001F600\"", "😀".as_bytes()),
    ];

    for (source, expected) in cases {
        let result = Lexer::new(source, 0).lex();
        assert!(result.errors.is_empty(), "{source} should lex cleanly");
        let inner = &source[1..source.len() - 1];
        assert_eq!(
            string_bytes(inner, false).as_deref(),
            Some(expected),
            "{source}"
        );
    }
}

#[test]
fn string_bytes_keeps_raw_backslashes() {
    assert_eq!(string_bytes("a\\nb", true).as_deref(), Some(&b"a\\nb"[..]));
}

#[test]
fn string_bytes_rejects_malformed_escapes() {
    assert!(string_bytes("\\q", false).is_none());
    assert!(string_bytes("\\x4", false).is_none());
    assert!(string_bytes("\\u0041", false).is_none());
    assert!(string_bytes("\\400", false).is_none());
}
