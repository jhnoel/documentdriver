use super::*;

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PA: &str = "<a:p><a:r><a:t>A</a:t></a:r></a:p>";
const PB: &str = "<a:p><a:r><a:t>B</a:t></a:r></a:p>";

fn tx_body() -> Path {
    path(&[p("txBody")])
}

fn body_xml(h: &Handle, i: i64) -> String {
    text(h.find_in(i, &tx_body()).unwrap().bytes())
}

fn frags(f: &[&str]) -> Vec<Option<Vec<u8>>> {
    f.iter().map(|f| Some(f.as_bytes().to_vec())).collect()
}

/// new_bodies gives both branches of s30 a new, empty text body.
fn new_bodies(w: &Rc<Workspace>) -> Rc<Handle> {
    let h = target(w, "slide1#30");
    h.ensure(&path(&[]), &p("txBody")).unwrap();
    h.ensure(&tx_body(), &a("bodyPr")).unwrap();
    h
}

#[test]
fn replaces_the_range() {
    let w = workspace();
    let h = target(&w, "slide1#3");
    let part = || text(w.tree(SLIDE1).unwrap().bytes());
    let (start, old) = (part(), body_xml(&h, 0));
    h.replace_paragraphs(&frags(&[&format!("{PA}\n{PB}")]))
        .unwrap();
    let want = format!("<p:txBody><a:bodyPr/><a:lstStyle/>{PA}\n{PB}</p:txBody>");
    assert_eq!(body_xml(&h, 0), want);
    // Everything outside the paragraph range keeps its bytes.
    assert_eq!(part().replacen(&want, &old, 1), start);
    want_verify(&w, "");
    assert_eq!(text(h.original_text_body(0).unwrap().unwrap().bytes()), old);
}

#[test]
fn inserts_when_none() {
    let w = workspace();
    // A body with a:lstStyle and no paragraph: after a:lstStyle.
    let h = target(&w, "slide1#2");
    let body = h.text_body(0).unwrap();
    for c in body.elements() {
        if pptx_derive::is(c, pptx_derive::DML, "p") {
            body.remove_child(c).unwrap();
        }
    }
    h.replace_paragraphs(&frags(&[PA])).unwrap();
    assert_eq!(
        body_xml(&h, 0),
        format!("<p:txBody><a:bodyPr/><a:lstStyle/>{PA}</p:txBody>")
    );
    // A new body in both mc branches: after a:bodyPr, each branch its own
    // fragment.
    let h30 = new_bodies(&w);
    h30.replace_paragraphs(&frags(&[PA, PB])).unwrap();
    for (i, para) in [PA, PB].iter().enumerate() {
        assert_eq!(
            body_xml(&h30, i as i64),
            format!("<p:txBody><a:bodyPr/>{para}</p:txBody>")
        );
    }
    want_verify(&w, "");
}

/// Prefixes in scope at p:txBody, or declared on the paragraphs
/// themselves, are accepted as written; others, and anything but a:p, are
/// refused.
#[test]
fn namespaces() {
    let w = workspace();
    let h = target(&w, "slide1#3");
    let own = format!(r#"<d:p xmlns:d="{NS_A}"><d:r><d:t>D</d:t></d:r></d:p>"#);
    h.replace_paragraphs(&frags(&[&own])).unwrap();
    assert!(body_xml(&h, 0).contains(&own));
    for (frag, want) in [
        ("<q:p><q:r/></q:p>", "prefix"),
        ("<a:r><a:t>x</a:t></a:r>", "a:r"),
        ("<p:sp/>", "p:sp"),
        (&format!("{PA}text"), "text outside"),
        ("", "no a:p"),
        ("<!-- c -->", "no a:p"),
        ("<a:p>", "parse"),
        (&format!(r#"<p xmlns="{NS_A}"/><x/>"#), "x"),
    ] {
        let start = body_xml(&h, 0);
        let err = h
            .replace_paragraphs(&frags(&[frag]))
            .unwrap_err()
            .to_string();
        assert!(err.contains(want), "{frag:?}: {err}, want {want:?}");
        assert_eq!(body_xml(&h, 0), start);
    }
    // Whitespace and comments between paragraphs are allowed.
    h.replace_paragraphs(&frags(&[&format!("{PA}\n  <!-- c -->{PB}")]))
        .unwrap();
    want_verify(&w, "");
}

/// One branch that cannot change leaves every branch as it was; None
/// leaves a branch alone.
#[test]
fn all_or_nothing() {
    let w = workspace();
    let h = new_bodies(&w);
    h.replace_paragraphs(&frags(&[PA, PA])).unwrap();
    let start = [body_xml(&h, 0), body_xml(&h, 1)];
    for f in [&[PB, "<a:r/>"][..], &[PB, "<q:p/>"], &[PB, ""], &[PB]] {
        assert!(h.replace_paragraphs(&frags(f)).is_err(), "{f:?}");
        assert_eq!([body_xml(&h, 0), body_xml(&h, 1)], start, "{f:?}");
    }
    h.replace_paragraphs(&[Some(PB.into()), None]).unwrap();
    assert!(body_xml(&h, 0).contains(PB) && body_xml(&h, 1) == start[1]);
    // A branch without a text body fails the whole call.
    h.find_in(1, &tx_body()).unwrap().remove().unwrap();
    let choice = body_xml(&h, 0);
    want_err(
        h.replace_paragraphs(&frags(&[PA, PA])),
        err_branch(),
        "slide1/s30 has no text body",
    );
    assert_eq!(body_xml(&h, 0), choice);
    // A body without a:bodyPr is refused too.
    let h3 = target(&w, "slide1#3");
    h3.find_in(0, &path(&[p("txBody"), a("bodyPr")]))
        .unwrap()
        .remove()
        .unwrap();
    want_err(h3.replace_paragraphs(&frags(&[PA])), err_branch(), "bodyPr");
}

/// The verifier holds the change to the target's own content, as for
/// every Handle mutator; changing another object's paragraphs by hand is
/// caught.
#[test]
fn untargeted() {
    let w = workspace();
    target(&w, "slide1#10")
        .replace_paragraphs(&frags(&[PA]))
        .unwrap();
    want_verify(&w, "");
    at(raw(&w, "slide1#3"), &path(&[p("txBody"), a("p")]))
        .remove()
        .unwrap();
    want_verify(&w, "object s3");
}
