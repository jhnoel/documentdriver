//! Animations of a shape's paragraphs follow the paragraphs a new text keeps.
use crate::deck_test::{deck, shape, slide};
use crate::laws_slide_test::{Pkg, apply_fixed};

const TEXT: &str = r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>@</a:t></a:r></a:p>"#;

/// timing is a p:timing with an animation of each paragraph range of shape
/// s2, and one of another shape's paragraph 1.
fn timing(ranges: &[(usize, usize)]) -> String {
    let target = |id: usize, (st, end): (usize, usize)| {
        format!(r#"<p:spTgt spid="{id}"><p:txEl><p:pRg st="{st}" end="{end}"/></p:txEl></p:spTgt>"#)
    };
    let own: String = ranges.iter().map(|r| target(2, *r)).collect();
    format!(
        "<p:timing><p:tnLst>{}{own}</p:tnLst></p:timing>",
        target(9, (1, 1))
    )
}

/// timed is a slide whose shape s2 holds a paragraph per text, with timing.
fn timed(texts: &str, ranges: &[(usize, usize)], more: &[String]) -> String {
    let paras: String = texts
        .chars()
        .map(|c| TEXT.replace('@', &c.to_string()))
        .collect();
    let objects = [&[shape(2, "@").replace(TEXT, &paras)], more].concat();
    slide(&objects).replace("</p:sld>", &format!("{}</p:sld>", timing(ranges)))
}

/// set is the plan operation op giving s2 a paragraph per letter.
fn set(op: &str, texts: &str) -> String {
    let html: String = texts
        .chars()
        .map(|c| format!(r#"<p lang=\"en-US\">{c}</p>"#))
        .collect();
    format!(r#"{{"op":"{op}","at":"slide1/s2","html":"{html}"}}"#)
}

/// An animation of paragraphs that text.set (and object.set html) keeps side
/// by side names them where they are after it; where that is not certain for
/// one of the shape's animations the timing tree stays as it is.
#[test]
fn text_follows_animations() {
    let twin = [shape(2, "twin")];
    type Ranges<'a> = &'a [(usize, usize)];
    let cases: [(&str, &str, Ranges, &str, Ranges, &[String]); 10] = [
        (
            "a new first paragraph",
            "abc",
            &[(2, 2), (0, 1)],
            "nabc",
            &[(3, 3), (1, 2)],
            &[],
        ),
        ("the first gone", "abc", &[(1, 2)], "bc", &[(0, 1)], &[]),
        (
            "a new last paragraph",
            "abc",
            &[(2, 2)],
            "abcn",
            &[(2, 2)],
            &[],
        ),
        ("the paragraph gone", "abc", &[(2, 2)], "na", &[(2, 2)], &[]),
        (
            "one of two gone",
            "abc",
            &[(0, 0), (2, 2)],
            "bc",
            &[(0, 0), (2, 2)],
            &[],
        ),
        (
            "the range parted",
            "abc",
            &[(0, 1)],
            "naxbc",
            &[(0, 1)],
            &[],
        ),
        (
            "one of two alike gone",
            "xaa",
            &[(1, 1)],
            "nxa",
            &[(1, 1)],
            &[],
        ),
        ("two alike kept", "aa", &[(1, 1)], "naa", &[(2, 2)], &[]),
        (
            "past the last paragraph",
            "abc",
            &[(3, 3)],
            "nabc",
            &[(3, 3)],
            &[],
        ),
        (
            "an id two shapes share",
            "abc",
            &[(2, 2)],
            "nabc",
            &[(2, 2)],
            &twin,
        ),
    ];
    for (name, texts, ranges, to, want, more) in cases {
        for op in ["text.set", "object.set"] {
            let path = deck(&timed(texts, ranges, more));
            apply_fixed(&path, &path, &[set(op, to)]).unwrap();
            let p = Pkg::open(&path).unwrap();
            let got = String::from_utf8(p.bytes("/ppt/slides/slide1.xml").to_vec()).unwrap();
            assert!(got.contains(&timing(want)), "{name}, {op}: {got}");
        }
    }
    // Equations are numbered anew after a write: which paragraph with one is
    // which is not certain, so an animation of it stays; one of another
    // paragraph follows.
    let sum = |x: &str| {
        format!(
            r#"<a:p><a14:m xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>{x}</m:t></m:r></m:oMath></a14:m></a:p>"#
        )
    };
    let plan = r#"{"op":"text.set","at":"slide1/s2","delete":["slide1/s2/equation:1"],"html":"<p lang=\"en-US\">m</p><p lang=\"en-US\">n</p><p><opaque data-ref=\"slide1/s2/equation:2\" data-kind=\"equation\"></opaque></p><p lang=\"en-US\">c</p>"}"#;
    for (was, want) in [((0, 0), (0, 0)), ((1, 1), (1, 1)), ((2, 2), (3, 3))] {
        let equations = format!("{}{}<a:p>", sum("X"), sum("Y"));
        let path = deck(&timed("c", &[was], &[]).replacen("<a:p>", &equations, 1));
        apply_fixed(&path, &path, &[plan.to_string()]).unwrap();
        let p = Pkg::open(&path).unwrap();
        let got = String::from_utf8(p.bytes("/ppt/slides/slide1.xml").to_vec()).unwrap();
        assert!(got.contains(&timing(&[want])), "equations, {was:?}: {got}");
    }
    // A text sent back to what it was, and one sent as it is, write nothing.
    let back = set("text.set", "abc");
    for plan in [
        vec![back.clone()],
        vec![set("text.set", "nabc"), back.clone()],
    ] {
        let path = deck(&timed("abc", &[(1, 2)], &[]));
        let before = std::fs::read(&path).unwrap();
        apply_fixed(&path, &path, &plan).unwrap();
        assert!(std::fs::read(&path).unwrap() == before, "{plan:?}");
    }
}
