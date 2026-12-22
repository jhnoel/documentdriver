use crate::edit_test::must_parse;
use crate::*;

/// After any sequence of attribute writes, RestoreAttr of every attribute
/// the writes touched gives back the start tag byte for byte as parsed: odd
/// spacing, single quotes, character references and attribute order
/// included. Rows are the writes (None removes) and the names restored.
#[test]
fn restore_attr() {
    let input = "<r xmlns:x=\"urn:x\"  a = 'one&#x20;two'\tb=\"&quot;q&quot;\" x:c=\"3\"><k/></r>";
    type Write = (&'static str, Option<&'static str>);
    let cases: [(&str, &[Write], &[&str]); 9] = [
        ("value set and restored", &[("a", Some("one two"))], &["a"]),
        ("value changed", &[("a", Some("other"))], &["a"]),
        (
            "reference rewritten",
            &[("b", Some("\"r\"")), ("b", Some("\"q\""))],
            &["b"],
        ),
        ("removed, back in place", &[("a", None)], &["a"]),
        (
            "middle removed",
            &[("b", None), ("x:c", Some("9"))],
            &["b", "x:c"],
        ),
        ("added then dropped", &[("d", Some("new"))], &["d"]),
        (
            "declaration added",
            &[("xmlns:y", Some("urn:y"))],
            &["xmlns:y"],
        ),
        (
            "all removed, restored out of order",
            &[("a", None), ("b", None), ("x:c", None)],
            &["x:c", "a", "b"],
        ),
        ("untouched", &[], &["a"]),
    ];
    for (name, writes, restore) in cases {
        let d = must_parse(input);
        let r = d.root().unwrap();
        for (attr, value) in writes {
            match value {
                Some(v) => r.set_attr(attr, v).unwrap(),
                None => assert!(r.remove_attr(attr)),
            }
        }
        for attr in restore {
            assert!(r.restore_attr(attr), "{name}: {attr}");
        }
        assert_eq!(String::from_utf8(d.bytes()).unwrap(), input, "{name}");
    }
}

/// The value the parsed tag held, decoded, whatever was written since;
/// absent for an attribute the input lacked and for an element built in code.
#[test]
fn original_attr() {
    let r = must_parse("<r a='one&#x20;two'/>").root().unwrap();
    r.set_attr("a", "changed").unwrap();
    r.set_attr("b", "new").unwrap();
    assert_eq!(r.original_attr("a").as_deref(), Some("one two"));
    assert_eq!(r.original_attr("b"), None);
    let e = new_element("", "", "e").unwrap();
    assert_eq!(e.original_attr("a"), None);
    assert!(!e.restore_attr("a"));
}
