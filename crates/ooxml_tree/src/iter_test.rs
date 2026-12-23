use crate::edit_test::{must_parse, slide};
use crate::*;

#[test]
fn iterators() {
    must_parse(&slide()).node().walk(&mut |n| {
        let mut children = Vec::new();
        let mut c = n.first_child();
        while let Some(k) = c {
            children.push(k);
            c = k.next_sibling();
        }
        assert_eq!(n.children(), children);
        assert_eq!(n.last_child(), children.last().copied());
        for (i, k) in children.iter().enumerate() {
            assert_eq!(k.prev_sibling(), i.checked_sub(1).map(|i| children[i]));
        }
        let elements: Vec<Node> = children
            .into_iter()
            .filter(|c| c.kind() == Kind::ElementNode)
            .collect();
        assert_eq!(n.elements(), elements);
        assert_eq!(n.has_elements(), !elements.is_empty());
        assert_eq!(n.first_element(), elements.first().copied());
        let want = n.attrs();
        let attrs: Vec<Attribute> = n
            .attrs_seq()
            .map(|(name, value)| Attribute { name, value })
            .collect();
        assert_eq!(attrs, want);
        assert_eq!(n.has_attrs(), !want.is_empty());
        assert!(n.attr_names_seq().eq(want.iter().map(|a| a.name)));
        true
    });
}

/// What a child iterator visits when its loop body edits the children.
#[test]
fn iterator_edits() {
    type Edit = fn(Node, Node);
    let cases: [(&str, Edit, &str, &str); 7] = [
        ("none", |_, _| {}, "a b c d", "<r><a/>t<b/><c/><d/></r>"),
        (
            "remove each",
            |_, c| c.remove().unwrap(),
            "a b c d",
            "<r>t</r>",
        ),
        (
            "remove b's next",
            |r, c| {
                if c.name() == "b" {
                    r.remove_child(r.elements()[2]).unwrap();
                }
            },
            "a b",
            "<r><a/>t<b/><d/></r>",
        ),
        (
            "remove a and its next",
            |r, c| {
                if c.name() == "a" {
                    c.remove().unwrap();
                    r.children()[0].remove().unwrap();
                }
            },
            "a",
            "<r><b/><c/><d/></r>",
        ),
        (
            "insert after",
            |r, c| {
                if c.name() == "b" {
                    r.insert_after(new_element("", "", "x").unwrap(), c)
                        .unwrap();
                }
            },
            "a b c d",
            "<r><a/>t<b/><x/><c/><d/></r>",
        ),
        (
            "insert before",
            |r, c| {
                if c.name() == "c" {
                    r.insert_before(new_element("", "", "x").unwrap(), c)
                        .unwrap();
                }
            },
            "a b c d",
            "<r><a/>t<b/><x/><c/><d/></r>",
        ),
        (
            "move to end",
            |r, c| {
                if c.name() == "a" {
                    c.remove().unwrap();
                    r.append_child(c).unwrap();
                }
            },
            "a b c d a",
            "<r>t<b/><c/><d/><a/></r>",
        ),
    ];
    for (name, edit, want, left) in cases {
        let r = must_parse("<r><a/>t<b/><c/><d/></r>").root().unwrap();
        let mut got = Vec::new();
        for c in r.elements_seq() {
            got.push(c.name());
            edit(r, c);
        }
        assert_eq!(got.join(" "), want, "{name}");
        assert_eq!(String::from_utf8(r.bytes()).unwrap(), left, "{name}");
    }
}

/// Attr finds what reading every attribute finds, however the tag is
/// written, before and after the attributes are the element's own.
#[test]
fn attr_agrees_with_attrs() {
    for tag in [
        "<r/>",
        "<r />",
        "<r a='1'/>",
        "<r\n\ta = \"x'y\"\r\nab='\"/>' b=''  >",
        "<x:r xmlns:x='u' xmlns='v' x:a='&lt;1' a='2' aa='3'>",
        "<r a='0123456789abcdef0123456789abcdef' é='ü&#10;' b='='/>",
    ] {
        let end = if tag.ends_with("/>") {
            ""
        } else if tag.starts_with("<x") {
            "</x:r>"
        } else {
            "</r>"
        };
        let d = parse_string(keep(format!("{tag}{end}"))).unwrap();
        let r = d.root().unwrap();
        assert!(
            r.local_is(r.local()) && !r.local_is("") && !r.local_is("rr") && !r.local_is("x:r"),
            "{tag}"
        );
        for own in [false, true] {
            if own {
                r.set_attr("new", "n").unwrap();
            }
            let all = r.attrs();
            for a in &all {
                assert_eq!(
                    r.attr(a.name).as_deref(),
                    Some(&*a.value),
                    "{tag}: {}",
                    a.name
                );
            }
            for no in ["", "c", "r", "x", "xm", "aaa", "'", "=", "/"] {
                assert_eq!(r.attr(no), None, "{tag}: {no}");
            }
        }
    }
}
