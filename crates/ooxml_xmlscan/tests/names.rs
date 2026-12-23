use ooxml_xmlscan::*;

#[test]
fn names() {
    for (s, name, qname) in [
        ("a", true, true),
        ("x:row", true, true),
        ("_a-b.c9", true, true),
        ("é", true, true),
        (":a", true, false),
        ("a:", true, false),
        ("a:b:c", true, false),
        ("", false, false),
        ("1a", false, false),
        ("-a", false, false),
        ("a b", false, false),
        ("é ", false, false),
    ] {
        assert_eq!((valid_name(s), valid_q_name(s)), (name, qname), "{s:?}");
    }
    assert!(b" \t\n\r".iter().all(|&c| is_space(c)) && !is_space(b'\x0c'));
    assert!(!is_name_start('-') && is_name_char('-') && is_name_start('\u{10000}'));
}

#[test]
fn invalid_chars() {
    for (s, at) in [
        (&b""[..], -1),
        ("plain\t\n\r é\u{1F600}".as_bytes(), -1),
        (b"\x00", 0),
        (b"\x1f", 0),
        (b"ab\x0b", 2),
        (b"a\x0cb\x01", 1),
        (b"\xc3\xa9\xff", 2),
        (b"\x01\xff", 0),
        ("x\u{FFFE}".as_bytes(), 1),
        ("xy\u{FFFF}".as_bytes(), 2),
        (b"\xed\xa0\x80", 0),
        ("\u{10FFFF}\x1f".as_bytes(), 4),
        // Past the first block, and across two.
        ("0123456789abcdef\t\u{FFFD}\x02".as_bytes(), 20),
        ("0123456789abcd\u{FFFE}".as_bytes(), 14),
    ] {
        assert_eq!(invalid_char_at_bytes(s), at, "{s:?}");
        if let Ok(s) = std::str::from_utf8(s) {
            assert_eq!((invalid_char_at(s), valid_chars(s)), (at, at < 0), "{s:?}");
        }
    }
}

/// Every C0 control (tab, line feed and carriage return stored, the rest
/// refused), U+FFFE and U+FFFF (refused), and stored characters at the
/// edges of the class.
#[test]
fn xml_char_rows() {
    let controls = ('\0'..' ').map(|r| (r, matches!(r, '\t' | '\n' | '\r')));
    let edges = [
        ' ',
        '\x7F',
        '\u{85}',
        '\u{D7FF}',
        '\u{E000}',
        '\u{FFFD}',
        '\u{10000}',
        '\u{1F600}',
        '\u{10FFFF}',
    ];
    for (r, ok) in controls
        .chain([('\u{FFFE}', false), ('\u{FFFF}', false)])
        .chain(edges.map(|r| (r, true)))
    {
        assert_eq!(is_xml_char(r), ok, "{r:?}");
        assert_eq!(
            invalid_char_at(&format!("a{r}b")),
            if ok { -1 } else { 1 },
            "{r:?}"
        );
    }
}

/// The fast path of invalid_char_at agrees with is_xml_char on every
/// character, so the class has one definition.
#[test]
fn invalid_char_at_is_is_xml_char() {
    let mut b = [0; 4];
    for r in '\0'..=char::MAX {
        assert_eq!(valid_chars(r.encode_utf8(&mut b)), is_xml_char(r), "{r:?}");
    }
}
