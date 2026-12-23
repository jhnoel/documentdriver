use crate::*;

/// The tokenizer, SetText and SetAttr refuse exactly the characters XML
/// cannot store.
#[test]
fn xml_char_rows() {
    let mut rows: Vec<(char, bool)> = ('\0'..' ')
        .map(|r| (r, matches!(r, '\t' | '\n' | '\r')))
        .collect();
    rows.extend([('\u{FFFE}', false), ('\u{FFFF}', false)]);
    let stored = [
        ' ',
        '\u{7F}',
        '\u{85}',
        '\u{D7FF}',
        '\u{E000}',
        '\u{FFFD}',
        '\u{10000}',
        '\u{1F600}',
        '\u{10FFFF}',
    ];
    rows.extend(stored.map(|r| (r, true)));
    for (r, ok) in rows {
        let s = format!("a{r}b");
        assert_eq!(
            parse(format!("<r>{s}</r>").as_bytes()).is_ok(),
            ok,
            "parse {r:?}"
        );
        let root = parse(b"<r/>").unwrap().root().unwrap();
        assert_eq!(root.set_text(&s).is_ok(), ok, "set_text {r:?}");
        assert_eq!(root.set_attr("v", &s).is_ok(), ok, "set_attr {r:?}");
    }
}
