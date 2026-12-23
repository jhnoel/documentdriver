// The laws of the Go fuzz targets, on their seeds and on every truncation
// and a sweep of one-byte changes of the short ones.
use crate::edit_test::{must_parse, must_select1, slide};
use crate::roundtrip_test::{rebuild_all, round_trip_cases};
use crate::*;
use gostd::Result;

fn seeds() -> Vec<String> {
    let mut out: Vec<String> = round_trip_cases()
        .into_iter()
        .map(|c| c.1)
        .filter(|s| s.len() < 4096)
        .collect();
    out.push(slide());
    out.push(
        r#"<a x="1"><b:c xmlns:b="u" b:y='2'/>t&amp;<![CDATA[z]]><!--c--><?p q?></a>"#.to_string(),
    );
    out
}

/// Records what Scan reports, one line per call.
#[derive(Default)]
struct Events(Vec<String>);

impl Visitor for Events {
    fn start(&mut self, n: Node) -> Result<()> {
        self.0.push(format!(
            "start {} {} {:?}",
            n.name(),
            n.span().unwrap().0,
            n.attrs()
        ));
        Ok(())
    }
    fn end(&mut self, n: Node) -> Result<()> {
        self.0.push(format!("end {} {:?}", n.name(), n.span()));
        Ok(())
    }
    fn leaf(&mut self, n: Node) -> Result<()> {
        self.0.push(format!("{:?} {:?}", n.kind(), n.raw_string()));
        Ok(())
    }
}

/// Reports the nodes below n to v as Scan does.
fn replay(n: Node, v: &mut Events) {
    for c in n.children() {
        if c.kind() != Kind::ElementNode {
            v.leaf(c).unwrap();
            continue;
        }
        v.start(c).unwrap();
        replay(c, v);
        v.end(c).unwrap();
    }
}

/// Checks that every element is its start tag, its children and its end
/// tag, and that no start tag reports a modification.
fn check_tags(doc: Document) {
    doc.node().walk(&mut |n| {
        if n.kind() == Kind::ElementNode {
            let mut b = n.start_tag().into_owned();
            if !n.end_tag().is_empty() {
                n.children().iter().for_each(|c| b.extend(c.bytes()));
                b.extend_from_slice(&n.end_tag());
            }
            assert_eq!(b, n.bytes());
            assert!(!n.start_tag_modified(), "{}", n.name());
        }
        true
    });
}

/// Any input the tokenizer accepts is reproduced byte for byte, untouched
/// and rebuilt, and rejecting is consistent with Check and Scan.
fn check_round_trip(input: &[u8]) {
    let mut got = Events::default();
    let scanned = scan(input, &mut got);
    let checked = check(input);
    let Ok(doc) = parse(input) else {
        assert!(
            checked.is_err() && scanned.is_err(),
            "parse failed but check or scan passed"
        );
        return;
    };
    checked.unwrap();
    scanned.unwrap();
    let mut want = Events::default();
    replay(doc.node(), &mut want);
    assert_eq!(got.0, want.0);
    assert_eq!(doc.bytes(), input);
    check_tags(doc);
    rebuild_all(doc);
    assert_eq!(doc.bytes(), input);
    check_tags(doc);
}

#[test]
fn fuzz_round_trip() {
    for s in seeds() {
        let b = s.as_bytes();
        check_round_trip(b);
        if b.len() > 512 {
            continue;
        }
        for i in 0..b.len() {
            check_round_trip(&b[..i]);
            for c in *b"<>/&;:=\"' \xffa\0]" {
                let mut m = b.to_vec();
                m[i] = c;
                check_round_trip(&m);
            }
        }
    }
}

#[test]
fn start_tag_modified_compares_bytes() {
    let off = must_select1(must_parse(&slide()), "//a:off");
    off.set_attr("x", "1").unwrap();
    assert!(off.start_tag_modified());
    off.set_attr("x", "100").unwrap();
    assert!(off.modified(), "stays set after A->B->A");
    assert!(!off.start_tag_modified());
    let sp = off.parent().unwrap().parent().unwrap().parent().unwrap();
    assert!(!sp.start_tag_modified());
}

/// Any value SetAttr accepts is written so that the output is well formed
/// and reads back as the same value, with the rest of the document unchanged.
#[test]
fn fuzz_set_attr() {
    for val in [
        "plain",
        "a\"b'c<d>&e",
        "tab\tnl\ncr\r",
        "\0",
        "",
        "&amp;",
        "é\u{1F600}",
    ] {
        for quote in ['"', '\''] {
            let doc = must_parse(&format!(r#"<r><e a={quote}x{quote} b="y"/><s/></r>"#));
            if doc.root().unwrap().elements()[0]
                .set_attr("a", val)
                .is_err()
            {
                assert_eq!(val, "\0");
                continue;
            }
            let out = String::from_utf8(doc.bytes()).unwrap();
            assert_eq!(
                must_parse(&out).root().unwrap().elements()[0]
                    .attr("a")
                    .unwrap(),
                val
            );
            assert!(
                out.ends_with(r#" b="y"/><s/></r>"#)
                    && out.starts_with(&format!("<r><e a={quote}")),
                "{out}"
            );
        }
    }
}

#[test]
fn check_tokens_agrees_with_parse() {
    let message = |r: Result<()>| r.err().map(|e| e.to_string());
    // The namespace fault comes first in the text, the token fault in Parse.
    let both = "<p:a><b></c></p:a>";
    let parsed = message(parse_string(both).map(|_| ()));
    assert_eq!(message(check_tokens(both)), parsed);
    assert_ne!(message(check(both.as_bytes())), parsed);
    // A namespace fault alone is none of its business.
    assert!(parse_string("<p:a/>").is_err());
    assert!(check_tokens("<p:a/>").is_ok());
    for src in [
        "<a/>",
        "<a",
        "<a>&#x110000;</a>",
        "<a b='1' b='2'/>",
        "<a/><b/>",
        "",
        "<a>]]></a>",
    ] {
        assert_eq!(
            message(check_tokens(src)),
            message(parse_string(src).map(|_| ())),
            "{src}"
        );
    }
}
