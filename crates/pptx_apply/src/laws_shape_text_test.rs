//! The shape text laws: text.set at every object read shows HTML for. The
//! text suites of tables and equations share its plan runner.
use crate::deck_test as decks;
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use gostd::rand::Rand;
use laws::{Suite, Target};
use ooxml_tree::Node;
use pptx_model::Object;
use std::rc::Rc;

/// objects are the objects of every readable slide of the deck at path, in
/// paint order, addressed as slide3/s17.
pub(crate) fn objects(path: &str) -> Result<Vec<(Target, Rc<Object>)>> {
    let (_open, d) = open_read(path)?;
    let mut out = Vec::new();
    for part in &d.slides {
        let Ok(s) = d.read_slide(part) else { continue };
        let objects = s.objects.borrow();
        out.extend(objects.iter().map(|o| {
            (
                Target {
                    part: part.to_string(),
                    addr: format!("{}/{}", s.name, o.id),
                },
                o.clone(),
            )
        }));
    }
    Ok(out)
}

/// Texts are targets with the HTML read shows for them.
pub(crate) type Texts = Vec<(Target, String)>;

/// shape_texts are the objects read shows HTML for, with that HTML.
pub(crate) fn shape_texts(path: &str) -> Result<Texts> {
    let html = |(t, o): (Target, Rc<Object>)| o.text.borrow().as_ref().map(|x| (t, x.html.clone()));
    Ok(objects(path)?.into_iter().filter_map(html).collect())
}

/// text_set is the text.set operation of html at an address.
pub(crate) fn text_set(at: &str, html: &str) -> String {
    op("text.set", at, &[("html", html.into())])
}

/// run_ops applies operations as one plan through run, writing dst (in
/// place when dst is src).
pub(crate) fn run_ops(src: &str, dst: &str, ops: &[String], opt: &Options) -> Result<ApplyResult> {
    let out = if src == dst {
        String::new()
    } else {
        dst.to_string()
    };
    run(
        src,
        format!(r#"{{"ops":[{}]}}"#, ops.join(",")).as_bytes(),
        &Options { out, ..opt.clone() },
    )
}

/// text_refused reports whether e is the documented refusal of a text write:
/// operation_failed (text the grammar cannot store so that it reads back).
/// Any other code breaks the law.
pub(crate) fn text_refused(e: &gostd::Error) -> bool {
    e.with_as(|e: &cli::Error| e.code == cli::CODE_OPERATION_FAILED)
        .unwrap_or(false)
}

/// text_suite is text.set over the targets read returns, their value the
/// HTML, varied by a paragraph of new text after the target's own, so that a
/// paragraph holding a link or an equation stays.
pub(crate) fn text_suite(
    name: &str,
    budget: usize,
    read: fn(&str) -> Result<Texts>,
    owns: fn(&Target, Node) -> bool,
    fail: &'static str,
) -> Suite<'static, String, String> {
    Suite {
        name: name.into(),
        read: Box::new(read),
        show: Box::new(String::clone),
        set: Box::new(|t, v| text_set(&t.addr, v)),
        vary: Box::new(|rng: &mut Rand, _, cur| format!("{cur}<p>law {}</p>", rng.int_n(10000))),
        apply: Box::new(|src, dst, ops| run_ops(src, dst, ops, &Options::default()).map(drop)),
        refused: Box::new(text_refused),
        units: pptx_ops_edit::units(),
        owns: Box::new(owns),
        fail: Box::new(move || text_set(fail, "<p>x</p>")),
        undo: None,
        sticky: None,
        budget,
    }
}

/// shape_suite is the text suite of shapes.
pub(crate) fn shape_suite(name: &str, budget: usize) -> Suite<'static, String, String> {
    text_suite(name, budget, shape_texts, owns, "slide1/s999999")
}

/// seed is a deck's seed for the random values: its size, whatever its path.
pub(crate) fn seed(path: &str) -> u64 {
    std::fs::metadata(path).unwrap().len()
}

/// damaged counts and reports a deck with a member that cannot be read (a
/// wrong checksum). Saving copies such a member as it is, but the laws, which
/// read every part to compare it, cannot run.
pub(crate) fn damaged(name: &str, path: &str, c: &mut Counts) -> bool {
    let damaged = opc::open(path).map(Opened).is_ok() && laws::parts(path).is_err();
    c.add(format!("{name} damaged member"), damaged.into());
    damaged
}

/// deck runs the shape text laws on the deck at path.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    if !damaged("shape text", path, &mut c) {
        c.report(
            "shape text",
            shape_suite("shape text", budget).check(path, seed(path)),
        );
    }
    c
}

/// mc_shape is a shape's choice and fallback in an mc:AlternateContent whose
/// choice requires a14, declaring the namespaces both use, as PowerPoint
/// writes an equation shape.
pub(crate) fn mc_shape(choice: &str, fallback: &str) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main">"#,
            r#"<mc:Choice Requires="a14">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
        ),
        choice, fallback
    )
}

/// text_box is a text box with id, sp_pr at the end of its p:spPr and the
/// paragraphs of its text body.
pub(crate) fn text_box(id: usize, sp_pr: &str, paragraphs: &str) -> String {
    format!(
        concat!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="TextBox {id}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>"#,
            r#"<p:spPr><a:xfrm><a:off x="457200" y="1371600"/><a:ext cx="2583656" cy="619337"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{sp_pr}</p:spPr>"#,
            r#"<p:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>"#,
        ),
        id = id,
        sp_pr = sp_pr,
        paragraphs = paragraphs
    )
}

/// PICTURE_TEXT is the paragraph of a fallback whose picture fill shows an
/// equation: one transparent space. The fixtures leave the picture fill out,
/// as they hold no image for it.
pub(crate) const PICTURE_TEXT: &str =
    r#"<a:p><a:r><a:rPr lang="en-US"><a:noFill/></a:rPr><a:t> </a:t></a:r></a:p>"#;

/// branches is a slide with a plain shape s2 and the two classes of shapes
/// whose mc:AlternateContent branches show different text, reduced from
/// corpus decks: s3 (Apache POI's stress013.pptx slide5 s34), an equation in
/// the choice and PICTURE_TEXT in the fallback; s4 (pandoc's equations.pptx
/// slide2 s3), different text in each.
fn branches() -> String {
    let run = |text: &str| {
        format!(
            r#"<m:r><a:rPr lang="en-US" i="1"><a:latin typeface="Cambria Math"/></a:rPr><m:t>{text}</m:t></m:r>"#
        )
    };
    let math = format!(
        concat!(
            r#"<a:p><a:pPr/><a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMathParaPr><m:jc m:val="centerGroup"/></m:oMathParaPr>"#,
            r#"<m:oMath>{}{}</m:oMath></m:oMathPara></a14:m><a:endParaRPr lang="en-US" sz="3600" dirty="0"/></a:p>"#,
        ),
        run("𝑥"),
        run("+1")
    );
    let text = |s: &str| {
        text_box(
            4,
            "",
            &format!(
                r#"<a:p><a:pPr lvl="0" indent="0" marL="0"><a:buNone/></a:pPr><a:r><a:rPr/><a:t>{s}</a:t></a:r></a:p>"#
            ),
        )
    };
    let body = r#"<a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0"><a:spAutoFit/></a:bodyPr>"#;
    decks::slide(&[
        decks::shape(2, "Title"),
        mc_shape(
            &text_box(3, "<a:noFill/>", &math).replace("<a:bodyPr/>", body),
            &text_box(3, "<a:noFill/>", PICTURE_TEXT),
        ),
        mc_shape(
            &text("From the unsupported choice"),
            &text("From the fallback"),
        ),
    ])
}

/// Shapes whose branches show different text: read's HTML sent back writes
/// nothing, the other branch included, and every new text reads back.
#[test]
fn shape_text_branches() {
    let c = deck(&decks::deck(&branches()), 1000);
    c.want(&[
        "shape text identity_plans",
        "shape text atomic_plans",
        "shape text atomic_stages",
        "shape text sequence_pairs",
    ]);
    assert_eq!(
        (c.0["shape text targets"], c.0["shape text inverse_ok"]),
        (3, 3),
        "{c:?}"
    );
}
