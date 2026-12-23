use crate::fake_test::{Fake, sp};
use crate::*;

/// FLD is a slide number field with the attributes PowerPoint writes.
const FLD: &str = r#"<a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:rPr lang="en-US" smtClean="0"/><a:pPr/><a:t>3</a:t></a:fld>"#;
const EQ: &str = r#"<a14:m><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath></a14:m>"#;
const AT: &str = "slide1/s3";

/// fld_ph is field n of slide1/s3 as read shows it.
fn fld_ph(n: i64, shown: &str) -> String {
    format!(r#"<opaque data-ref="{AT}/field:{n}" data-kind="field" data-text="{shown}"></opaque>"#)
}

/// eq_ph is equation 1 of slide1/s3 as read shows it.
fn eq_ph() -> String {
    format!(r#"<opaque data-ref="{AT}/equation:1" data-kind="equation"></opaque>"#)
}

/// run is a plain run.
fn run(s: &str) -> String {
    format!(r#"<a:r><a:rPr lang="en-US"/><a:t>{s}</a:t></a:r>"#)
}

/// body is a shape with one paragraph holding inner.
fn body(inner: &str) -> String {
    sp(&format!(
        "<p:txBody><a:bodyPr/><a:lstStyle/><a:p>{inner}</a:p></p:txBody>"
    ))
}

/// set writes html to slide1/s3 with the delete list del.
fn set(f: &Fake, html: &str, del: &[&str]) -> gostd::Result<()> {
    let del: Vec<String> = del.iter().map(|s| s.to_string()).collect();
    set_at(f, html, None, AT, &del, &[])
}

/// A field shows as a placeholder in its own formatting and stays a field
/// through every edit that sends it back; its data-text changes nothing.
#[test]
fn field_placeholders() {
    let src = body(&(run("Page ") + FLD + &run(" of 9")));
    let ph = fld_ph(1, "3");
    let read = format!(r#"<p lang="en-US">Page {ph} of 9</p>"#);
    let f = Fake::new(&[&src]);
    assert_eq!(render_at(&read_body(f.body(0)), AT), read);
    let bold = FLD.replacen(r#" smtClean"#, r#" b="1" smtClean"#, 1);
    for (html, want) in [
        (
            read.replacen(r#" data-kind="field" data-text="3""#, "", 1),
            run("Page ") + FLD + &run(" of 9"),
        ),
        (
            read.replacen(r#"data-text="3""#, r#"data-text="7""#, 1),
            run("Page ") + FLD + &run(" of 9"),
        ),
        (
            read.replacen("Page ", "Slide ", 1),
            run("Slide ") + FLD + &run(" of 9"),
        ),
        (
            format!(r#"<p lang="en-US">{ph} is the page</p>"#),
            FLD.to_string() + &run(" is the page"),
        ),
        (
            read.replacen(&ph, &format!("<b>{ph}</b>"), 1),
            run("Page ") + &bold + &run(" of 9"),
        ),
    ] {
        let f = Fake::new(&[&src]);
        set(&f, &html, &[]).unwrap_or_else(|e| panic!("{html}: {e}"));
        assert_eq!(f.xml(0), body(&want), "{html}");
    }
}

/// A field left out is refused unless delete lists it, and a data-ref that
/// names none, or one twice, names nothing.
#[test]
fn field_refusals() {
    let f = Fake::new(&[&body(&(run("Page ") + FLD))]);
    let err = set(&f, "<p>Page 3</p>", &[]).unwrap_err();
    let refs = err.with_as(|e: &MissingError| e.refs.clone());
    assert_eq!(refs, Some(vec![format!("{AT}/field:1")]), "{err}");
    assert!(err.to_string().ends_with("to remove the field"), "{err}");
    let one = fld_ph(1, "");
    for (html, del) in [
        (fld_ph(2, ""), None),
        (one.repeat(2), None),
        (eq_ph(), None),
        ("x".into(), Some("slide1/s3/field:2")),
        (one, Some("slide1/s3/field:1")),
    ] {
        let del: Vec<&str> = del.into_iter().collect();
        let err = set(&f, &format!("<p>{html}</p>"), &del).unwrap_err();
        assert!(err.with_as(|_: &RefError| ()).is_some(), "{html}: {err}");
    }
    assert_eq!(f.replaces.get(), 0);
    set(&f, "<p>Page 3</p>", &["slide1/s3/field:1"]).unwrap();
    assert!(!f.xml(0).contains("a:fld"), "{}", f.xml(0));
}

/// Fields and equations of one text are numbered apart, and text.replace
/// works beside a field but never on one.
#[test]
fn field_beside() {
    let date = FLD.replacen("slidenum", "datetime1", 1);
    let src = body(&(date.clone() + &run("a ") + EQ + &run(" b") + FLD));
    let f = Fake::new(&[&src]);
    replace_text(&f, "b", "c", false, 0).unwrap();
    assert_eq!(f.xml(0), src.replacen(" b<", " c<", 1));
    let err = replace_text(&f, "c3", "x", false, 0).unwrap_err();
    assert!(
        err.is(&err_crossing()) && err.to_string().contains("field"),
        "{err}"
    );
    // Swapped, each keeps its own bytes.
    let html = format!(
        r#"<p lang="en-US">{}{}{}</p>"#,
        fld_ph(2, ""),
        eq_ph(),
        fld_ph(1, "")
    );
    set(&f, &html, &[]).unwrap();
    assert_eq!(f.xml(0), body(&(FLD.to_string() + EQ + &date)));
}

/// Another mc:AlternateContent version with as many fields keeps its own;
/// one without shows the field's text.
#[test]
fn field_branches() {
    let choice = body(&(run("Page ") + FLD));
    let other = choice.replacen("<a:t>3<", "<a:t>4<", 1);
    let f = Fake::new(&[&choice, &other, &body(&run("Page 3"))]);
    let html = format!(r#"<p lang="en-US">Slide {}</p>"#, fld_ph(1, ""));
    set(&f, &html, &[]).unwrap();
    assert_eq!(f.xml(0), choice.replacen("Page", "Slide", 1));
    assert_eq!(f.xml(1), other.replacen("Page", "Slide", 1));
    assert_eq!(f.html(2), r#"<p lang="en-US">Slide 3</p>"#);
}

/// A field in a paragraph's own mc:AlternateContent shows as plain text, and
/// no edit makes it plain text or drops it: what touches its paragraph is
/// refused, what does not keeps it.
#[test]
fn field_in_alternate_content() {
    let ac = format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14">"#,
            "{0}</mc:Choice><mc:Fallback>{0}</mc:Fallback></mc:AlternateContent>",
        ),
        FLD
    );
    let src = body(&(run("Page ") + &ac + "</a:p><a:p>" + &run("Second")));
    let first = r#"<p lang="en-US">Page 3</p>"#;
    let f = Fake::new(&[&src]);
    for html in [
        r#"<p lang="en-US">Slide 3</p><p lang="en-US">Second</p>"#,
        r#"<p lang="en-US">Second</p>"#,
        &format!(r#"<p lang="en-US">Second</p>{first}"#),
        r#"<p lang="en-US"><b>Page 3</b></p>"#,
        "",
    ] {
        let err = set(&f, html, &[]).unwrap_err();
        assert!(err.is(&err_unsupported()), "{html}: {err}");
    }
    let err = replace_text(&f, "3", "4", false, 0).unwrap_err();
    assert!(err.is(&err_crossing()), "{err}");
    assert_eq!(f.replaces.get(), 0);
    set(&f, &format!(r#"{first}<p lang="en-US">Third</p>"#), &[]).unwrap();
    assert_eq!(f.xml(0), src.replacen("Second", "Third", 1));
}
