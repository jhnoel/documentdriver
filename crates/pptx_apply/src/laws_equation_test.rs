//! The laws of text beside equations: read shows an equation as a
//! placeholder with its address, and a text write keeps the equations whose
//! placeholders it holds, byte for byte.
use crate::deck_test as decks;
use crate::laws_shape_text_test::*;
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use gostd::json::Value;
use laws::{Suite, Target};

/// INLINE is an equation between runs, DISPLAY one in a paragraph of its
/// own (pandoc's test/pptx-reader/equations.pptx slide1 s3).
const INLINE: &str = r#"<a14:m><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>n</m:t></m:r></m:den></m:f></m:oMath></a14:m>"#;
const DISPLAY: &str = r#"<a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>E</m:t></m:r><m:r><m:t>=</m:t></m:r><m:r><m:t>m</m:t></m:r></m:oMath></m:oMathPara></a14:m>"#;

/// equations is a slide with a plain shape s2 and three equation shapes,
/// reduced from corpus decks: s3 (pandoc's equations.pptx slide1 s3), an a14
/// choice without a fallback, two equations among text; s4 (LibreOffice's
/// import-characters.pptx slide1 s5), an equation in a shape outside
/// mc:AlternateContent; s5 (Apache POI's stress013.pptx slide5 s34), an a14
/// choice holding the equation and a fallback whose picture shows it.
fn equations() -> String {
    let para = |inner: &str| {
        format!(r#"<a:p><a:pPr marL="0" indent="0"><a:buNone/></a:pPr>{inner}</a:p>"#)
    };
    let run = |s: &str| format!(r#"<a:r><a:rPr lang="en-US"/><a:t>{s}</a:t></a:r>"#);
    let mixed = [
        para(&[&run("The mean is "), INLINE, &run(" here.")].concat()),
        para(DISPLAY),
        para(&run("After the equations.")),
    ]
    .concat();
    let pandoc = format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14">"#,
            "{}</mc:Choice></mc:AlternateContent>",
        ),
        text_box(3, "", &mixed)
    );
    let bare = text_box(
        4,
        "",
        &para(&format!(r#"{DISPLAY}<a:endParaRPr lang="en-US"/>"#)),
    );
    let choice = text_box(
        5,
        "<a:noFill/>",
        &format!(r#"<a:p><a:pPr/>{DISPLAY}<a:endParaRPr lang="en-US" sz="3600"/></a:p>"#),
    );
    decks::slide(&[
        decks::shape(2, "Title"),
        pandoc,
        bare.replacen(
            "<p:sp>",
            r#"<p:sp xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main">"#,
            1,
        ),
        mc_shape(&choice, &text_box(5, "<a:noFill/>", PICTURE_TEXT)),
    ])
}

/// renumbered is html with its placeholders, each kind numbered where they
/// stand, as read after a write numbers them.
fn renumbered(html: &str) -> String {
    let mut pieces = html.split("data-ref=\"");
    let mut out = pieces.next().unwrap_or_default().to_string();
    let mut next = [("equation", 0), ("field", 0)];
    for piece in pieces {
        let (addr, rest) = piece.split_once('"').unwrap_or((piece, ""));
        let last = addr.rsplit('/').next().unwrap_or(addr);
        let kind = last.split_once(':').map_or("", |(kind, _)| kind);
        let addr = match next.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => {
                *n += 1;
                format!("{kind}:{n}")
            }
            None => addr.to_string(),
        };
        out += &format!("data-ref=\"{addr}\"{rest}");
    }
    out
}

/// equation_texts are the shape texts that hold an equation or a field; the
/// others are the shape text suite's.
fn equation_texts(path: &str) -> Result<Texts> {
    let mut texts = shape_texts(path)?;
    texts.retain(|(_, html)| html.contains("<opaque"));
    Ok(texts)
}

/// equation_suite is the shape text suite on equations, varied by text just
/// before the first placeholder, which keeps each equation, in its order.
fn equation_suite(budget: usize) -> Suite<'static, String, String> {
    Suite {
        read: Box::new(equation_texts),
        show: Box::new(|v| renumbered(v)),
        vary: Box::new(|rng, _, cur| {
            let html = cur.replacen("<opaque", &format!("law {} <opaque", rng.int_n(10000)), 1);
            // As read writes it: text and a field of one format in two spans.
            pptx_ops_text::render(&pptx_ops_text::parse(&html).expect("read's html"))
        }),
        ..shape_suite("equation text", budget)
    }
}

/// deck runs the equation text laws on the deck at path.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    if !damaged("equation text", path, &mut c) {
        c.report(
            "equation text",
            equation_suite(budget).check(path, seed(path)),
        );
    }
    c
}

/// The laws on each class of equation shape, the picture fallback included.
#[test]
fn equation_text() {
    let c = deck(&decks::deck(&equations()), 1000);
    c.want(&[
        "equation text identity_plans",
        "equation text atomic_plans",
        "equation text atomic_stages",
        "equation text sequence_pairs",
    ]);
    assert_eq!(
        (
            c.0["equation text targets"],
            c.0["equation text inverse_ok"]
        ),
        (3, 3),
        "{c:?}"
    );
}

/// html_of is the HTML read shows for the object at an address.
pub(crate) fn html_of(path: &str, at: &str) -> String {
    let found = shape_texts(path)
        .unwrap()
        .into_iter()
        .find(|(t, _)| t.addr == at);
    found
        .unwrap_or_else(|| panic!("{path}: no html for {at}"))
        .1
}

/// placeholder is the placeholder of the equation at an address.
fn placeholder(at: &str) -> String {
    format!(r#"<opaque data-ref="{at}" data-kind="equation"></opaque>"#)
}

/// What an agent sees: an equation left out is refused, naming it, and
/// deleted when delete lists it, in that shape only; a reference or delete
/// entry naming nothing is not_found at its path; and a picture fallback
/// refuses a deletion.
#[test]
fn equation_placeholders() {
    let src = decks::deck(&equations());
    let out = format!("{}/out.pptx", decks::temp_dir());
    let (first, second) = ("slide1/s3/equation:1", "slide1/s3/equation:2");
    let para = |lang: &str, inner: &str| {
        format!(
            r#"<p style="margin-left:0pt;text-indent:0pt" data-bullet="none"{lang}>{inner}</p>"#
        )
    };
    let lang = r#" lang="en-US""#;
    let opening = para(lang, &format!("The mean is {} here.", placeholder(first)));
    let closing = para(lang, "After the equations.");
    let dropped = format!("{opening}{closing}");
    let all = format!("{opening}{}{closing}", para("", &placeholder(second)));
    assert_eq!(html_of(&src, "slide1/s3"), all);
    let bare = html_of(&src, "slide1/s4");
    assert!(
        bare.contains(&placeholder("slide1/s4/equation:1")),
        "outside mc:AlternateContent: {bare}"
    );
    assert_eq!(
        html_of(&src, "slide1/s5"),
        format!("<p>{}</p>", placeholder("slide1/s5/equation:1"))
    );

    let deleting = |at: &str, html: &str, gone: &[&str]| {
        op(
            "text.set",
            at,
            &[
                ("html", html.into()),
                ("delete", Value::from(gone.to_vec())),
            ],
        )
    };
    for (name, op, want) in [
        (
            "left out",
            text_set("slide1/s3", &dropped),
            (cli::CODE_OPERATION_FAILED, "ops[0].html", second),
        ),
        (
            "names nothing",
            text_set("slide1/s3", &all.replacen("equation:2", "equation:3", 1)),
            (cli::CODE_NOT_FOUND, "ops[0].html", ""),
        ),
        (
            "another shape's",
            text_set("slide1/s4", &all),
            (cli::CODE_NOT_FOUND, "ops[0].html", ""),
        ),
        (
            "delete names nothing",
            deleting("slide1/s3", &dropped, &[second, "slide1/s4/equation:1"]),
            (cli::CODE_NOT_FOUND, "ops[0].delete[1]", ""),
        ),
        (
            "picture fallback",
            deleting("slide1/s5", "<p>x</p>", &["slide1/s5/equation:1"]),
            (cli::CODE_OPERATION_FAILED, "ops[0].delete", ""),
        ),
    ] {
        let err = run_ops(&src, &out, &[op], &Options::default()).expect_err(name);
        let e = err
            .with_as(cli::Error::clone)
            .unwrap_or_else(|| panic!("{name}: not a contract error: {err}"));
        assert_eq!((&*e.code, &*e.path, &*e.detail), want, "{name}: {e}");
        assert!(
            !std::path::Path::new(&out).exists(),
            "{name}: a refused plan wrote"
        );
    }

    let done = run_ops(
        &src,
        &out,
        &[deleting("slide1/s3", &dropped, &[second])],
        &Options::default(),
    )
    .unwrap();
    assert_eq!(done.result.deleted, [second]);
    assert_eq!(html_of(&out, "slide1/s3"), dropped);
    let part = "/ppt/slides/slide1.xml";
    let [before, after] = [&src, &out]
        .map(|path| String::from_utf8(laws::parts(path).unwrap().remove(part).unwrap()).unwrap());
    assert_eq!(
        after.matches(DISPLAY).count(),
        before.matches(DISPLAY).count() - 1,
        "{after}"
    );
    assert!(after.contains(INLINE), "{after}");
    let s3 = Target {
        part: part.into(),
        addr: "slide1/s3".into(),
    };
    laws::untargeted(&src, &out, part, &*pptx_ops_edit::units(), &|e| {
        owns(&s3, e)
    })
    .unwrap();
}

/// A copy made of a text whose picture is stale (the object's, a group's, a
/// slide's, a copy's) is reported too; one made before the edit is not.
#[test]
fn stale_picture_copies() {
    // The fixture leaves the fallback's picture fill out; here it counts.
    let slide = equations();
    let (choice, fallback) = slide.rsplit_once("<a:noFill/></p:spPr>").unwrap();
    let fill = "<a:blipFill><a:blip/><a:stretch><a:fillRect/></a:stretch></a:blipFill></p:spPr>";
    let src = decks::deck(&format!("{choice}{fill}{fallback}"));
    let out = format!("{}/out.pptx", decks::temp_dir());
    let shown = html_of(&src, "slide1/s5");
    let edit = || text_set("slide1/s5", &shown.replacen("<p>", "<p>Mass is ", 1));
    let dup = |at: &str, name: &str| op("object.duplicate", at, &[("as", name.into())]);
    let group = || {
        r#"{"op":"group.create","name":"G","at":["slide1/s2","slide1/s5"],"as":"g"}"#.to_string()
    };
    let edit_copy = text_set(
        "$a",
        r#"<p>x <opaque data-ref="$a/equation:1"></opaque></p>"#,
    );
    for (ops, want) in [
        (
            vec![edit(), dup("slide1/s5", "a"), dup("$a", "b")],
            "slide1/s5 slide1/s6 slide1/s7",
        ),
        (vec![dup("slide1/s5", "a"), edit()], "slide1/s5"),
        (
            vec![dup("slide1/s5", "a"), edit_copy, dup("$a", "b")],
            "slide1/s6 slide1/s7",
        ),
        (vec![edit(), group(), dup("$g", "h")], "slide1/s5 slide1/s9"),
        (
            vec![edit(), op("slide.duplicate", "slide1", &[])],
            "slide1/s5 slide2/s5",
        ),
    ] {
        let done = run_ops(&src, &out, &ops, &Options::default()).unwrap();
        let stale = done.result.hazards.iter();
        let ids: Vec<&str> = stale
            .filter(|h| h.kind == "stale_picture")
            .map(|h| &*h.at)
            .collect();
        assert_eq!(ids.join(" "), want, "{ops:?}");
    }
}
