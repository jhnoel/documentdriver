//! The law of vsdx find: a match without not_replaceable is one
//! text.replace takes at the match's address with the query as select, after
//! which find shows the new text there; one with it is one text.replace
//! refuses.
use crate::laws_test::law_run;
use crate::testdrawing::{Drawing, fixture, patched};
use std::collections::BTreeSet;
use std::rc::Rc;
use vsdx_ops::TextReplaceSpec;
use vsdx_read::{FindRequest, Match};

/// WITH is what the law writes over a match.
const WITH: &str = "Zq\u{e9}";

/// find_in returns the matches of query in the drawing at path.
fn find_in(path: &str, query: &str, ignore_case: bool) -> Vec<Match> {
    let req = FindRequest {
        query: query.into(),
        ignore_case,
        ..Default::default()
    };
    let input = std::fs::read(path).unwrap();
    vsdx_read::find(&input, "", &req).unwrap().matches
}

/// probes are the queries tried on a text: its first and last word, and the
/// two characters around each line end.
fn probes(s: &str) -> Vec<String> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let mut out: Vec<String> = [words.first(), words.last()]
        .into_iter()
        .flatten()
        .map(|w| w.to_string())
        .collect();
    for (at, _) in s.match_indices('\n') {
        let (a, b) = (&s[..at], &s[at + 1..]);
        if let (Some(a), Some(b)) = (a.chars().last(), b.chars().next()) {
            out.push(format!("{a}\n{b}"));
        }
    }
    out.dedup();
    out
}

/// law checks the law on every text of d, and returns the reasons seen.
fn law(d: &Drawing) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let dst = d.dir.file("found.vsdx");
    for m in find_in(&d.path, "", false) {
        for q in probes(&m.text) {
            let hit = |path: &str, q: &str| {
                let all = find_in(path, q, false);
                all.into_iter().find(|h| h.at == m.at)
            };
            let hit_now = hit(&d.path, &q).unwrap_or_else(|| panic!("{}: {q:?}", m.at));
            assert_eq!(hit_now.text, m.text, "{}", m.at);
            let spec = TextReplaceSpec {
                at: m.at.clone(),
                select: q.clone(),
                with: WITH.into(),
                all: true,
                ..Default::default()
            };
            let done = law_run(&d.path, &dst, &[Rc::new(spec)], "");
            let why = hit_now.not_replaceable;
            assert_eq!(
                done.is_ok(),
                why.is_empty(),
                "{}: {q:?} is {why:?}: {:?}",
                m.at,
                done.err()
            );
            if why.is_empty() {
                let after = hit(&dst, WITH).map(|h| h.text);
                assert_eq!(after, Some(m.text.replace(&q, WITH)), "{}: {q:?}", m.at);
            }
            seen.insert(why);
        }
    }
    seen
}

/// The law on every fixture, which between them hold most reasons.
#[test]
fn replaceable() {
    let mut seen = BTreeSet::new();
    for name in [
        "v1-minimal",
        "v2-master",
        "v3-styles",
        "v4-groups",
        "v5-glue",
        "v6-data",
        "v7-text",
        "v8-pages",
        "v9-rotation",
        "v15-foreign",
        "v20-refs",
    ] {
        seen.extend(law(&fixture(name)));
    }
    let want = ["", "field", "line_break", "paragraph_break", "shape_data"];
    assert_eq!(seen, want.map(String::from).into());
}

/// The law on texts the fixtures have none of: with a line break, in a
/// container, list or callout, and of a picture, a guide and another object.
#[test]
fn not_replaceable() {
    const PAGE: &str = "visio/pages/page1.xml";
    let reasons = |d: &Drawing| law(d).into_iter().collect::<Vec<_>>();
    let broken = patched("v7-text", &[(PAGE, "two\tend", "two\u{2028}end")]);
    assert_eq!(
        reasons(&broken),
        ["", "field", "line_break", "paragraph_break"]
    );
    for kind in ["Container", "List", "Callout", "Heading"] {
        let user = format!(
            "<Section N='User'><Row N='msvStructureType'><Cell N='Value' V='{kind}' U='STR'/></Row></Section><Section N='Geometry'"
        );
        let d = patched("v7-text", &[(PAGE, "<Section N='Geometry'", &user)]);
        let container = reasons(&d) == ["container"];
        assert_eq!(container, kind != "Heading", "{kind}");
    }
    let text = "<Text>Some words</Text>";
    let (rel, object, guide) = (
        "<ForeignData ForeignType='Bitmap'",
        "<ForeignData ForeignType='Object'",
        "</Section></Shape></Shapes>",
    );
    let d = patched(
        "v15-foreign",
        &[
            (PAGE, rel, &format!("{text}{rel}")),
            (PAGE, object, &format!("{text}{object}")),
            (PAGE, guide, &format!("</Section>{text}</Shape></Shapes>")),
        ],
    );
    assert_eq!(reasons(&d), ["other", "picture"]);
}

/// A search in either case marks what the text's own spelling is refused
/// for, also where folding changes a text's length.
#[test]
fn ignored_case() {
    const PAGE: &str = "visio/pages/page1.xml";
    let d = patched("v7-text", &[(PAGE, "Title", "\u{212a}\u{212a} Title")]);
    for (query, want) in [("TITLE", ""), ("KK TITLE", ""), ("END 3", "field")] {
        let m = find_in(&d.path, query, true).remove(0);
        assert_eq!(m.not_replaceable, want, "{query}");
    }
}
