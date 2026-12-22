use ooxml_xmlscan::*;

fn edit(start: i64, end: i64, text: &str) -> Edit {
    Edit {
        start,
        end,
        text: text.to_string(),
    }
}

fn set(name: &str, value: &str) -> AttrEdit {
    AttrEdit {
        name: name.to_string(),
        value: value.to_string(),
        remove: false,
    }
}

fn del(name: &str) -> AttrEdit {
    AttrEdit {
        name: name.to_string(),
        value: String::new(),
        remove: true,
    }
}

#[test]
fn apply_edits() {
    let src = "0123456789";
    let mut edits = [
        edit(8, 9, "x"),
        edit(2, 4, ""),
        edit(5, 5, "a"),
        edit(5, 5, "b"),
        edit(5, 6, "-"),
    ];
    assert_eq!(apply(src, &mut edits).unwrap(), "014ab-67x9");
    assert_eq!(apply(src, &mut []).unwrap(), src);
    for bad in [
        &mut [edit(1, 4, ""), edit(3, 5, "")][..],
        &mut [edit(-1, 2, "")],
        &mut [edit(4, 3, "")],
        &mut [edit(9, 11, "")],
    ] {
        assert!(apply(src, bad).unwrap_err().is(&err_overlap()), "{bad:?}");
    }
}

#[test]
fn edit_tags() {
    for (tag, edits, want) in [
        // Existing attributes keep spacing, '=' and quote.
        (
            "<col  min = '1' max=\"2\"/>",
            &[set("min", "3")][..],
            "<col  min = '3' max=\"2\"/>",
        ),
        (
            "<col min='1'/>",
            &[set("min", "it's")],
            "<col min='it&apos;s'/>",
        ),
        // Equal decoded value: no change.
        (
            "<a v=\"x&amp;y\"/>",
            &[set("v", "x&y")],
            "<a v=\"x&amp;y\"/>",
        ),
        // New attributes go right after the last closing quote, in order,
        // double-quoted; trailing whitespace stays before the close.
        (
            "<col min=\"1\" max=\"2\"  />",
            &[set("width", "9"), set("customWidth", "1")],
            "<col min=\"1\" max=\"2\" width=\"9\" customWidth=\"1\"  />",
        ),
        (
            "<col min='1'>",
            &[set("w", "a\"<")],
            "<col min='1' w=\"a&quot;&lt;\">",
        ),
        // No attributes: right after the name.
        ("<col />", &[set("min", "1")], "<col min=\"1\" />"),
        ("<x:col/>", &[set("min", "1")], "<x:col min=\"1\"/>"),
        // Removal takes the leading whitespace; absent removal is a no-op.
        (
            "<c r=\"A1\"\n  s=\"2\" t=\"n\"/>",
            &[del("s"), del("zz")],
            "<c r=\"A1\" t=\"n\"/>",
        ),
        // Removing the last attribute and adding one: the new one lands
        // where the removed one ended.
        (
            "<c r=\"A1\" s=\"2\"/>",
            &[del("s"), set("t", "s")],
            "<c r=\"A1\" t=\"s\"/>",
        ),
        // The last edit of a name wins.
        ("<c r=\"A1\"/>", &[set("r", "B2"), del("r")], "<c/>"),
        // Tab, line feed and carriage return become references.
        (
            "<a/>",
            &[set("v", "a\tb\nc\r")],
            "<a v=\"a&#9;b&#10;c&#13;\"/>",
        ),
    ] {
        assert_eq!(edit_tag(tag, next(tag, 0).unwrap(), edits).unwrap(), want);
    }
    let src = "<p><c r=\"1\"/></p>";
    let c = next(src, 3).unwrap();
    assert_eq!(edit_tag(src, c, &[]).unwrap(), "<c r=\"1\"/>");
    for e in [
        set("1x", "v"),
        set("a:b:c", "v"),
        set("v", "\x01"),
        set("v", "\u{FFFF}"),
        del(""),
    ] {
        assert!(
            edit_tag(src, c, std::slice::from_ref(&e))
                .unwrap_err()
                .is(&err_value()),
            "{e:?}"
        );
    }
    let end = next(src, 13).unwrap();
    assert!(
        edit_tag(src, end, &[set("a", "b")])
            .unwrap_err()
            .is(&err_syntax())
    );
}

/// Holds edit_tag to the tree's set_attr and remove_attr for edits of
/// existing attributes and removals. A new attribute is left out: the tree
/// picks its quote, edit_tag always writes '"'.
#[test]
fn edit_tag_matches_set_attr() {
    let values = [
        "1",
        "",
        "new",
        "q\"uote",
        "ap'os",
        "<&>",
        "tab\there",
        "multi\nline",
    ];
    for src in [
        "<a x=\"1\" y='2'/>",
        "<a  x = \"1\"\ny='2'   z=\"&amp;\"/>",
        "<a x=\"1\"></a>",
        "<a xmlns:p=\"u\" p:x=\"1\" y=\"2\"/>",
    ] {
        let tok = next(src, 0).unwrap();
        for a in attrs(src, tok) {
            let name = a.name(src);
            for e in values.iter().map(|v| set(name, v)).chain([del(name)]) {
                let root = ooxml_tree::parse_string(src).unwrap().root().unwrap();
                if e.remove {
                    root.remove_attr(name);
                } else {
                    root.set_attr(name, &e.value).unwrap();
                }
                let got = edit_tag(src, tok, std::slice::from_ref(&e)).unwrap();
                assert_eq!(got.as_bytes(), &*root.start_tag(), "{src} {e:?}");
            }
        }
    }
}
