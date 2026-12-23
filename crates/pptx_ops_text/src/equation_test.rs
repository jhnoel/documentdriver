use crate::fake_test::{Fake, sp};
use crate::*;

/// Equations reduced from pandoc's test/pptx-reader/equations.pptx slide1
/// (an inline equation between runs, then a display equation in a
/// paragraph of its own).
const EQ_INLINE: &str = r#"<a14:m><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath></a14:m>"#;
const EQ_DISPLAY: &str = r#"<a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>E</m:t></m:r><m:r><m:t>=</m:t></m:r><m:r><m:t>m</m:t></m:r></m:oMath></m:oMathPara></a14:m>"#;
const AT: &str = "slide1/s3";

fn eq_sp() -> String {
    sp(&[
        r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>The mean is </a:t></a:r>"#,
        EQ_INLINE,
        r#"<a:r><a:rPr lang="en-US"/><a:t> here.</a:t></a:r></a:p><a:p><a:pPr algn="ctr"/>"#,
        EQ_DISPLAY,
        r#"<a:endParaRPr lang="en-US"/></a:p><a:p><a:r><a:rPr lang="en-US"/><a:t>After.</a:t></a:r></a:p></p:txBody>"#,
    ]
    .concat())
}

/// eq_ph is the placeholder read shows for equation n of the shape.
fn eq_ph(n: i64) -> String {
    format!("<opaque data-ref=\"{AT}/equation:{n}\" data-kind=\"equation\"></opaque>")
}

/// eq_html is what read shows of the shape's text.
fn eq_html() -> String {
    format!(
        "<p lang=\"en-US\">The mean is {} here.</p><p style=\"text-align:center\">{}</p><p lang=\"en-US\">After.</p>",
        eq_ph(1),
        eq_ph(2)
    )
}

fn shown(f: &Fake, i: i64) -> String {
    render_at(&read_body(f.body(i)), AT)
}

fn set_eq(f: &Fake, html: &str, del: &[&str]) -> gostd::Result<()> {
    let del: Vec<String> = del.iter().map(|s| s.to_string()).collect();
    set_at(f, html, None, AT, &del, &[])
}

#[test]
fn read_shows_placeholders() {
    let f = Fake::new(&[&eq_sp()]);
    assert_eq!(shown(&f, 0), eq_html());
    assert_eq!(f.html(0), eq_html().replace("slide1/s3/", ""));
    assert!(parse(&eq_html()).is_ok());
}

#[test]
fn parse_at_is_the_inverse_of_render_at() {
    let read = read_body(Fake::new(&[&eq_sp()]).body(0));
    assert!(equal(&parse_at(&eq_html(), AT).unwrap(), &read));
    // Another shape's equations do not read as this one's.
    assert!(!equal(&parse_at(&eq_html(), "slide1/s4").unwrap(), &read));
}

#[test]
fn html_sent_back_writes_nothing() {
    let f = Fake::new(&[&eq_sp()]);
    set_eq(&f, &eq_html(), &[]).unwrap();
    assert_eq!(f.replaces.get(), 0);
}

#[test]
fn moved_equations_keep_their_bytes() {
    let f = Fake::new(&[&eq_sp()]);
    let h = format!(
        "<p lang=\"en-US\">The mean is  here.{}</p><p style=\"text-align:center\">{}</p><p lang=\"en-US\">After.</p>",
        eq_ph(1),
        eq_ph(2)
    );
    set_eq(&f, &h, &[]).unwrap();
    assert!(
        f.xml(0).contains(&format!(
            "<a:t>The mean is  here.</a:t></a:r>{EQ_INLINE}</a:p>"
        )),
        "{}",
        f.xml(0)
    );
    assert!(f.xml(0).contains(EQ_DISPLAY));
    // Across paragraphs: the display equation joins the last paragraph,
    // its own goes.
    let h = format!(
        "<p lang=\"en-US\">The mean is  here.{}</p><p lang=\"en-US\">After.{}</p>",
        eq_ph(1),
        eq_ph(2)
    );
    set_eq(&f, &h, &[]).unwrap();
    assert!(
        f.xml(0).contains(&format!(
            "<a:t>After.</a:t></a:r>{EQ_DISPLAY}</a:p></p:txBody>"
        )),
        "{}",
        f.xml(0)
    );
    assert_eq!(shown(&f, 0), h);
    // Two equations swapped keep their own bytes.
    let f = Fake::new(&[&eq_sp()]);
    let h = format!(
        "<p lang=\"en-US\">The mean is {} here.</p><p style=\"text-align:center\">{}</p><p lang=\"en-US\">After.</p>",
        eq_ph(2),
        eq_ph(1)
    );
    set_eq(&f, &h, &[]).unwrap();
    assert!(
        f.xml(0)
            .contains(&format!("The mean is </a:t></a:r>{EQ_DISPLAY}")),
        "{}",
        f.xml(0)
    );
    assert!(
        f.xml(0)
            .contains(&format!("<a:pPr algn=\"ctr\"/>{EQ_INLINE}")),
        "{}",
        f.xml(0)
    );
}

#[test]
fn left_out_equations_must_be_deleted() {
    let f = Fake::new(&[&eq_sp()]);
    let h = "<p lang=\"en-US\">The mean is  here.</p><p lang=\"en-US\">After.</p>";
    let err = set_eq(&f, h, &[]).unwrap_err();
    let refs = err.with_as(|m: &MissingError| m.refs.join(" ")).unwrap();
    assert_eq!(refs, "slide1/s3/equation:1 slide1/s3/equation:2");
    assert_eq!(f.replaces.get(), 0);
    set_eq(&f, h, &["slide1/s3/equation:2", "slide1/s3/equation:1"]).unwrap();
    assert!(!f.xml(0).contains("a14:m>"), "{}", f.xml(0));
    assert_eq!(shown(&f, 0), h);
}

#[test]
fn addresses_that_name_nothing_are_refused() {
    let html = eq_html();
    let cases: [(String, &[&str], i64); 6] = [
        (html.replace("equation:2", "equation:3"), &[], -1),
        (
            html.replace("slide1/s3/equation:2", "slide1/s4/equation:2"),
            &[],
            -1,
        ),
        (html.replace(&eq_ph(2), &eq_ph(1)), &[], -1),
        (html.clone(), &["slide1/s3/equation:9"], 0),
        (html.clone(), &["slide1/s3/equation:1"], 0),
        (
            html.replace(&eq_ph(2), ""),
            &["slide1/s3/equation:2", "slide1/s3/equation:2"],
            1,
        ),
    ];
    for (h, del, want) in cases {
        let f = Fake::new(&[&eq_sp()]);
        let err = set_eq(&f, &h, del).unwrap_err();
        assert_eq!(
            err.with_as(|e: &RefError| e.delete),
            Some(want),
            "{h}: {err}"
        );
        assert_eq!(f.replaces.get(), 0);
    }
}

/// A version PowerPoint filled with a picture of the text is never written:
/// not by text.set or text.replace, and an edit it cannot follow is
/// refused. One with a picture fill and visible text is no picture of it.
#[test]
fn a_picture_fallback_is_left_alone() {
    let choice = sp(&format!(
        "<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Area is </a:t></a:r>{EQ_DISPLAY}</a:p></p:txBody>"
    ));
    let fill = |text: &str| {
        sp(&format!(
            r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:noFill/></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody>"#
        ))
        .replacen("<p:spPr/>", "<p:spPr><a:blipFill><a:blip/></a:blipFill></p:spPr>", 1)
    };
    let picture = fill("\u{a0}");
    let f = Fake::new(&[&choice, &picture]);
    assert!(picture_fallback(&f));
    assert!(!picture_fallback(&Fake::new(&[
        &choice,
        &fill("Area is x")
    ])));
    let plain = sp("<p:txBody><a:bodyPr/><a:p><a:r><a:t>a</a:t></a:r></a:p></p:txBody>");
    assert!(!picture_fallback(&Fake::new(&[&plain, &picture])));
    let edited = format!("<p>Volume is {} now</p>", eq_ph(1));
    set_eq(&f, &edited, &[]).unwrap();
    assert_eq!((shown(&f, 0), f.xml(1)), (edited, picture.clone()));
    assert_eq!(replace_text(&f, "Volume", "Mass", false, 0).unwrap(), 1);
    let edited = format!("<p>Mass is {} now</p>", eq_ph(1));
    assert_eq!((shown(&f, 0), f.xml(1)), (edited, picture));
    // A version that shows other text still has to hold the match.
    let other = Fake::new(&[&choice, &fill("x")]);
    let err = replace_text(&other, "Area", "Mass", false, 0).unwrap_err();
    assert!(err.is(&err_no_match()), "{err}");
    let err = set_eq(&f, "<p>none</p>", &["slide1/s3/equation:1"]).unwrap_err();
    assert!(err.is(&err_unsupported()), "{err}");
}

/// An a14 choice with the equation and a fallback without it, which holds
/// text and no picture: the fallback can follow text edits that keep the
/// equations where they are, not a move or a delete.
#[test]
fn a_text_fallback_follows_text_edits_only() {
    let choice = sp(&format!(
        r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr/>{EQ_DISPLAY}<a:endParaRPr lang="en-US"/></a:p></p:txBody>"#
    ));
    let picture = sp(
        r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:noFill/></a:rPr><a:t> </a:t></a:r></a:p></p:txBody>"#,
    );
    let f = Fake::new(&[&choice, &picture]);
    let read = shown(&f, 0);
    set_eq(&f, &read, &[]).unwrap();
    assert_eq!(f.replaces.get(), 0);
    set_eq(&f, &format!("{read}<p>Note</p>"), &[]).unwrap();
    assert_eq!(shown(&f, 0), format!("{read}<p>Note</p>"));
    assert_eq!(f.html(1), "<p></p><p>Note</p>");
    set_eq(&f, &format!("<p>Before {}</p><p>Note</p>", eq_ph(1)), &[]).unwrap();
    assert_eq!(f.html(1), "<p>Before </p><p>Note</p>");
    let swapped = eq_html()
        .replace("equation:1", "equation:x")
        .replace("equation:2", "equation:1")
        .replace("equation:x", "equation:2");
    let cases: [(&str, &str, &[&str]); 2] = [
        (&choice, "<p>Note</p>", &["slide1/s3/equation:1"]),
        (&eq_sp(), &swapped, &[]),
    ];
    for (choice, h, del) in cases {
        let f = Fake::new(&[choice, &picture]);
        let err = set_eq(&f, h, del).unwrap_err();
        assert!(err.is(&err_unsupported()), "{h}: {err}");
        assert_eq!(f.replaces.get(), 0);
    }
    // A branch holding the same equations follows every edit.
    let f = Fake::new(&[&choice, &choice]);
    set_eq(&f, &format!("<p>Before {}</p>", eq_ph(1)), &[]).unwrap();
    assert_eq!(f.xml(0), f.xml(1));
}

#[test]
fn replace_does_not_cross_an_equation() {
    let f = Fake::new(&[&eq_sp()]);
    let err = replace_text(&f, "is  here", "x", false, 0).unwrap_err();
    assert!(err.is(&err_no_match()), "{err}");
    let err = replace_text(&f, "is \u{fffc} here", "x", false, 0).unwrap_err();
    assert!(err.is(&err_crossing()), "{err}");
    replace_text(&f, "mean", "median", false, 0).unwrap();
    assert!(
        f.xml(0)
            .contains(&format!("<a:t>The median is </a:t></a:r>{EQ_INLINE}")),
        "{}",
        f.xml(0)
    );
}

#[test]
fn mark_in_reads_only_the_given_address() {
    let two = held_by_counts();
    let eq = |n| Some(Mark { field: false, n });
    let fld = |n| Some(Mark { field: true, n });
    for (r, at, want) in [
        ("s1/equation:2", "s1", eq(2)),
        ("equation:2", "", eq(2)),
        ("s1/field:1", "s1", fld(1)),
        ("s1/field:2", "s1", None),
        ("s1/equation:3", "s1", None),
        ("s1/equation:0", "s1", None),
        ("s1/equation:01", "s1", None),
        ("s1/equation:", "s1", None),
        ("s2/equation:1", "s1", None),
        ("equation:1", "s1", None),
        ("s1equation:1", "s1", None),
    ] {
        assert_eq!(mark_in(r, at, two), want, "{r}");
    }
}

/// held_by_counts are the counts of a text with two equations and a field.
fn held_by_counts() -> Counts {
    let p = format!("<p:txBody><a:p>{EQ_INLINE}{EQ_DISPLAY}<a:fld/></a:p></p:txBody>");
    let f = Fake::new(&[&sp(&p)]);
    held_in(f.body(0)).counts()
}
