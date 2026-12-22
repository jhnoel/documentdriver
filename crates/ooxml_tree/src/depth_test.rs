use crate::edit_test::must_parse;
use crate::*;
use std::collections::BTreeMap;

/// The tokenizer's nesting cap: MAX_DEPTH as usize elements parse (and walk,
/// serialise and re-check), one more is a SyntaxError, never a panic, in
/// documents and fragments alike, self-closing or not.
#[test]
fn max_depth() {
    let nested = |depth: usize| "<e>".repeat(depth) + &"</e>".repeat(depth);
    let doc = must_parse(&nested(MAX_DEPTH as usize));
    let mut n = 0;
    doc.node().walk(&mut |_| {
        n += 1;
        true
    });
    assert_eq!(n, MAX_DEPTH as usize + 1);
    check(&doc.root().unwrap().bytes()).unwrap();
    for input in [
        nested(MAX_DEPTH as usize + 1),
        "<e>".repeat(MAX_DEPTH as usize) + "<e/>" + &"</e>".repeat(MAX_DEPTH as usize),
        "<e>".repeat(100 * MAX_DEPTH as usize),
    ] {
        let err = parse(input.as_bytes()).unwrap_err();
        assert!(err.find::<SyntaxError>().is_some());
        assert!(
            err.to_string().contains("nested more than 512 deep"),
            "{err}"
        );
        assert!(parse_fragment(input.as_bytes(), &BTreeMap::new()).is_err());
    }
}

/// Edits can nest deeper than the parser does; no walk recurses.
#[test]
fn built_deeper_than_the_cap() {
    let root = must_parse("<r/>").root().unwrap();
    let mut top = new_element("urn:x", "x", "e").unwrap();
    for _ in 0..200_000 {
        let e = new_element("urn:x", "x", "e").unwrap();
        e.link(top, None);
        top = e;
    }
    root.append_child(top).unwrap();
    assert_eq!(root.find_all("", "none").len(), 0);
    assert_eq!(
        root.bytes().len(),
        r#"<r><x:e xmlns:x="urn:x"></x:e></r>"#.len() + 199_999 * 11 + 6
    );
}

/// Walk keeps document order and skips the descendants of a node the
/// function rejects.
#[test]
fn walk_order_and_skip() {
    let mut got = Vec::new();
    must_parse("<a><b><c/><d/></b><e><f/></e><g/></a>")
        .root()
        .unwrap()
        .walk(&mut |n| {
            got.push(n.name());
            n.name() != "e"
        });
    assert_eq!(got.join(","), "a,b,c,d,e,g");
}

/// A document chooses its prefixes: a hundred thousand of them, each used
/// once, take time in their number, not in its square.
#[test]
fn many_prefixes() {
    let n = 100_000;
    let decls: String = (0..n).map(|i| format!(" xmlns:p{i}='u{i}'")).collect();
    let uses: String = (0..n).map(|i| format!("<p{i}:e p{i}:a=''/>")).collect();
    let start = std::time::Instant::now();
    check(format!("<r{decls}>{uses}</r>").as_bytes()).unwrap();
    assert!(start.elapsed().as_secs() < 30, "took {:?}", start.elapsed());
}
