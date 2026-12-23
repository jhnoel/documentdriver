//! Fields (a:fld: a slide number, a date) in a plan: text written round one
//! keeps it, and one that goes is named in delete and listed in deleted.
use crate::deck_test as decks;
use crate::laws_equation_test::{deck, html_of};
use crate::laws_shape_text_test::*;
use crate::laws_test::*;
use crate::*;
use gostd::json::Value;

/// field is an a:fld as PowerPoint writes one, with the run attributes attrs.
fn field(typ: &str, attrs: &str, text: &str) -> String {
    format!(
        r#"<a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="{typ}"><a:rPr lang="en-US"{attrs}/><a:pPr/><a:t>{text}</a:t></a:fld>"#
    )
}

/// placeholder is the placeholder read shows for the field at addr.
fn placeholder(addr: &str, shown: &str) -> String {
    format!(r#"<opaque data-ref="{addr}" data-kind="field" data-text="{shown}"></opaque>"#)
}

/// fields is a slide with a shape s3 with a slide number formatted as its
/// neighbours and a date in bold, one s4 with a slide number, and a table s5 with a slide number in row
/// 1, cell 2.
fn fields() -> String {
    let run = |s: &str| format!(r#"<a:r><a:rPr lang="en-US"/><a:t>{s}</a:t></a:r>"#);
    let num = field("slidenum", "", "1");
    let text = [
        run("Page "),
        num.clone(),
        run(" on "),
        field("datetime1", r#" b="1""#, "1/2/2026"),
    ];
    let cell = |inner: &str| {
        format!(
            "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p>{inner}</a:p></a:txBody><a:tcPr/></a:tc>"
        )
    };
    let row = |cells: String| format!(r#"<a:tr h="370840">{cells}</a:tr>"#);
    let grid = r#"<a:tblPr/><a:tblGrid><a:gridCol w="914400"/><a:gridCol w="914400"/></a:tblGrid>"#;
    let rows = row(cell(&run("a")) + &cell(&(run("Slide ") + &num)))
        + &row(cell(&run("b")) + &cell(&run("c")));
    decks::slide(&[
        decks::shape(2, "Title"),
        text_box(3, "", &format!("<a:p>{}</a:p>", text.concat())),
        text_box(4, "", &format!("<a:p>{}{num}</a:p>", run("Also "))),
        decks::table_frame(5, &(grid.to_string() + &rows)),
    ])
}

/// The laws of text beside fields.
#[test]
fn field_text() {
    let c = deck(&decks::deck(&fields()), 1000);
    c.want(&[
        "equation text identity_plans",
        "equation text inverse_ok",
        "equation text atomic_plans",
        "equation text sequence_pairs",
    ]);
}

/// What an agent sees: a field left out is refused, naming it; one listed in
/// delete is listed in deleted as the input numbered it, whatever the plan
/// did before; and so is one that goes with its table row.
#[test]
fn field_plans() {
    let src = decks::deck(&fields());
    let out = format!("{}/out.pptx", decks::temp_dir());
    let (one, two) = ("slide1/s3/field:1", "slide1/s3/field:2");
    let read = format!(
        r#"<p lang="en-US">Page {} on <b>{}</b></p>"#,
        placeholder(one, "1"),
        placeholder(two, "1/2/2026")
    );
    assert_eq!(html_of(&src, "slide1/s3"), read);
    let set = |html: &str, gone: &[&str]| {
        let gone = Value::from(gone.to_vec());
        op(
            "text.set",
            "slide1/s3",
            &[("html", html.into()), ("delete", gone)],
        )
    };
    let both = format!("{one}, {two}");
    for (op, want) in [
        (
            text_set("slide1/s3", "<p>Page 1 on today</p>"),
            (cli::CODE_OPERATION_FAILED, "ops[0].html", &*both),
        ),
        (
            set(&read, &[one]),
            (cli::CODE_NOT_FOUND, "ops[0].delete[0]", ""),
        ),
    ] {
        let err = run_ops(&src, &out, &[op], &Options::default()).unwrap_err();
        let e = err.with_as(cli::Error::clone).unwrap();
        assert_eq!((&*e.code, &*e.path, &*e.detail), want, "{e}");
    }

    // The first op puts the date first, so it is field:1 for the second.
    let swapped = format!(
        r#"<p lang="en-US"><b>{}</b>: {}</p>"#,
        placeholder(two, ""),
        placeholder(one, "")
    );
    let number = format!(r#"<p lang="en-US">Page {}</p>"#, placeholder(two, ""));
    let row = op("row.delete", "slide1/s5/row:1", &[]);
    let done = run_ops(
        &src,
        &out,
        &[set(&swapped, &[]), set(&number, &[one]), row],
        &Options::default(),
    )
    .unwrap();
    assert_eq!(done.result.deleted, [two, "slide1/s5/row:1"]);
    let left = format!(r#"<p lang="en-US">Page {}</p>"#, placeholder(one, "1"));
    assert_eq!(html_of(&out, "slide1/s3"), left);
    // What a deleted row or column held is not listed beside it, not even
    // what the plan took out first.
    let cut = op(
        "text.set",
        "slide1/s5/row:1/cell:2",
        &[
            ("html", "<p>x</p>".into()),
            (
                "delete",
                Value::from(vec!["slide1/s5/row:1/cell:2/field:1"]),
            ),
        ],
    );
    let column = op("column.delete", "slide1/s5/column:2", &[]);
    let row = op("row.delete", "slide1/s5/row:1", &[]);
    let gone = |ops: &[String]| {
        run_ops(&src, &out, ops, &Options::default())
            .unwrap()
            .result
            .deleted
    };
    let cell = "slide1/s5/row:1/cell:2/field:1";
    assert_eq!(gone(std::slice::from_ref(&cut)), [cell]);
    assert_eq!(gone(&[cut.clone(), column]), ["slide1/s5/column:2"]);
    assert_eq!(gone(&[cut, row]), ["slide1/s5/row:1"]);
    // A field removed from a copy the plan made was never the input's.
    let copy = op("slide.duplicate", "slide1", &[("as", "c".into())]);
    let on_copy = |s: &str| s.replace("slide1/s3", "$c/s3");
    let cut = on_copy(&set(&number, &[one]));
    let done = run_ops(&src, &out, &[copy, cut], &Options::default()).unwrap();
    assert!(done.result.deleted.is_empty(), "{:?}", done.result.deleted);
}
