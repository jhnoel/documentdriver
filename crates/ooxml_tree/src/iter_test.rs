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
        let elements: Vec<Node> = children.into_iter().filter(|c| c.kind() == Kind::ElementNode).collect();
        assert_eq!(n.elements(), elements);
        assert_eq!(n.has_elements(), !elements.is_empty());
        assert_eq!(n.first_element(), elements.first().copied());
        let want = n.attrs();
        let attrs: Vec<Attribute> = n.attrs_seq().map(|(name, value)| Attribute { name, value }).collect();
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
        ("remove each", |_, c| c.remove().unwrap(), "a b c d", "<r>t</r>"),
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
                    r.insert_after(new_element("", "", "x").unwrap(), c).unwrap();
                }
            },
            "a b c d",
            "<r><a/>t<b/><x/><c/><d/></r>",
        ),
        (
            "insert before",
            |r, c| {
                if c.name() == "c" {
                    r.insert_before(new_element("", "", "x").unwrap(), c).unwrap();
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
