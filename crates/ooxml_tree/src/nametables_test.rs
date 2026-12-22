use ooxml_xmlscan::{is_name_char, is_name_start, valid_chars, valid_q_name};

// The old_* functions are the reference the shared xmlscan tables are
// checked against.

fn old_is_name_start(r: char) -> bool {
    matches!(u32::from(r),
        0x3A | 0x5F | 0x41..=0x5A | 0x61..=0x7A | 0xC0..=0xD6 | 0xD8..=0xF6 | 0xF8..=0x2FF
        | 0x370..=0x37D | 0x37F..=0x1FFF | 0x200C..=0x200D | 0x2070..=0x218F | 0x2C00..=0x2FEF
        | 0x3001..=0xD7FF | 0xF900..=0xFDCF | 0xFDF0..=0xFFFD | 0x10000..=0xEFFFF)
}

fn old_is_name_char(r: char) -> bool {
    old_is_name_start(r)
        || matches!(u32::from(r), 0x2D | 0x2E | 0x30..=0x39 | 0xB7 | 0x300..=0x36F | 0x203F..=0x2040)
}

fn old_is_xml_char(r: char) -> bool {
    matches!(u32::from(r), 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
}

fn old_valid_q_name(s: &str) -> bool {
    let mut chars = s.chars();
    if !chars.next().is_some_and(old_is_name_start) || !chars.all(old_is_name_char) {
        return false;
    }
    match s.split_once(':') {
        Some((prefix, local)) => !prefix.is_empty() && !local.is_empty() && !local.contains(':'),
        None => true,
    }
}

/// Valid names with colons at every position, empty parts and non-ASCII
/// starts.
fn q_name_table() -> Vec<String> {
    let parts = [
        "a", "b", "", "0", "-", ".", "é", "×", "÷", "ÿ", "α", "_", "x-y", "x.y", "x_2",
    ];
    let mut out = Vec::new();
    for p in parts {
        out.push(p.to_string());
        for q in parts {
            out.push(format!("{p}:{q}"));
            out.extend(parts[..5].iter().map(|r| format!("{p}:{q}:{r}")));
        }
    }
    let more = [
        ":",
        "::",
        "a::b",
        ":a",
        "a:",
        "xml:space",
        "xmlns",
        "a b",
        "a/b",
        "x\0y",
        "a:b:c:d",
        "é:α",
    ];
    out.extend(more.map(String::from));
    out
}

#[test]
fn name_tables_equivalent() {
    for r in '\0'..=char::MAX {
        assert_eq!(
            is_name_start(r),
            old_is_name_start(r),
            "is_name_start({r:?})"
        );
        assert_eq!(is_name_char(r), old_is_name_char(r), "is_name_char({r:?})");
        let mut buf = [0; 4];
        assert_eq!(
            valid_chars(r.encode_utf8(&mut buf)),
            old_is_xml_char(r),
            "valid_chars({r:?})"
        );
    }
    for s in q_name_table() {
        assert_eq!(
            valid_q_name(&s),
            old_valid_q_name(&s),
            "valid_q_name({s:?})"
        );
        assert_eq!(
            valid_chars(&s),
            s.chars().all(old_is_xml_char),
            "valid_chars({s:?})"
        );
    }
}
