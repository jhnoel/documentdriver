//! text.set and text.replace on an object of one or two branches.

use crate::fake_test::{Fake, sp};
use crate::*;
use pptx_derive::{DML, is};

/// The API box of the diagram fixture.
const DIAGRAM_BODY: &str = r##"<p:txBody><a:bodyPr wrap="none"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" b="1"/><a:t>API</a:t></a:r><a:r><a:rPr lang="en-US" sz="1200"><a:solidFill><a:schemeClr val="accent2"><a:lumMod val="75000"/></a:schemeClr></a:solidFill></a:rPr><a:t> Gateway &amp; co</a:t></a:r><a:br><a:rPr lang="en-US"/></a:br><a:r><a:rPr lang="en-US" i="1" u="sng"><a:latin typeface="+mj-lt"/></a:rPr><a:t>v2</a:t></a:r></a:p><a:p><a:pPr marL="285750" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US" dirty="0"/><a:t>bullet</a:t></a:r><a:endParaRPr lang="en-US" dirty="0"/></a:p></p:txBody>"##;

/// Its html.
const DIAGRAM_HTML: &str = r##"<p style="text-align:center" lang="en-US"><b>API</b><span style="font-size:12pt" data-color="accent2 lumMod=75000 #?"> Gateway &amp; co</span><br/><i><u><span style="font-family:var(--mj-lt)">v2</span></u></i></p><ul><li style="margin-left:22.5pt;text-indent:-22.5pt" data-char="•" data-bu-font="'Arial'" lang="en-US">bullet</li></ul>"##;

fn must_set(f: &Fake, h: &str) {
    set(f, h).unwrap_or_else(|e| panic!("set({h:?}): {e}"));
    let got = read_body(f.body(0));
    assert!(
        equal(&got, &parse(h).unwrap()),
        "after set({h:?}): {}",
        render(&got)
    );
}

fn para_xml(f: &Fake, i: usize) -> String {
    let p = f
        .body(0)
        .elements_seq()
        .filter(|&c| is(c, DML, "p"))
        .nth(i)
        .unwrap();
    String::from_utf8(p.bytes()).unwrap()
}

#[test]
fn set_identity_is_no_op() {
    let f = Fake::new(&[&sp(DIAGRAM_BODY)]);
    let before = f.xml(0);
    assert_eq!(f.html(0), DIAGRAM_HTML);
    must_set(&f, DIAGRAM_HTML);
    assert_eq!((f.replaces.get(), f.xml(0)), (0, before));
    // With the displayed colour the agent sees, still a no-op.
    must_set(&f, &DIAGRAM_HTML.replacen("#?", "#C55A11", 1));
    assert_eq!(f.replaces.get(), 0, "displayed colour counted as a change");
}

/// Changing the bullet text: paragraph 0 keeps its bytes, the bullet
/// paragraph keeps its pPr and endParaRPr, the run its rPr.
#[test]
fn set_changed_paragraph_carries() {
    let f = Fake::new(&[&sp(DIAGRAM_BODY)]);
    let p0 = para_xml(&f, 0);
    must_set(&f, &DIAGRAM_HTML.replace("bullet<", "bullets<"));
    assert_eq!(para_xml(&f, 0), p0);
    assert_eq!(
        para_xml(&f, 1),
        r##"<a:p><a:pPr marL="285750" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US" dirty="0"/><a:t>bullets</a:t></a:r><a:endParaRPr lang="en-US" dirty="0"/></a:p>"##
    );
}

/// The new run takes the covering run's rPr with b set, the new paragraph
/// takes the previous paragraph's pPr (Enter) with what the HTML shows set
/// as it says, and its run says only what the HTML says.
#[test]
fn set_formatting_overlay() {
    let f = Fake::new(&[&sp(DIAGRAM_BODY)]);
    must_set(
        &f,
        r##"<p style="text-align:center" lang="en-US"><b>API</b><span style="font-size:12pt" data-color="accent2 lumMod=75000 #?"> Gateway &amp; co</span><br/><i><u><span style="font-family:var(--mj-lt)">v2</span></u></i></p><ul><li style="margin-left:22.5pt;text-indent:-22.5pt" data-char="•" data-bu-font="'Arial'" lang="en-US"><b>bul</b>let</li><li style="margin-left:22.5pt;text-indent:-22.5pt" data-char="•" data-bu-font="'Arial'"><span style="color:var(--accent1)">next</span></li></ul>"##,
    );
    assert_eq!(
        para_xml(&f, 1),
        r##"<a:p><a:pPr marL="285750" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US" b="1" dirty="0"/><a:t>bul</a:t></a:r><a:r><a:rPr lang="en-US" dirty="0"/><a:t>let</a:t></a:r><a:endParaRPr lang="en-US" dirty="0"/></a:p>"##
    );
    assert_eq!(
        para_xml(&f, 2),
        r##"<a:p><a:pPr marL="285750" indent="-285750"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:rPr><a:t>next</a:t></a:r></a:p>"##
    );
}

#[test]
fn set_property_changes() {
    let f = Fake::new(&[&sp(DIAGRAM_BODY)]);
    must_set(
        &f,
        r##"<p data-level="2" data-bullet="none" lang="en-US"><b>API</b><span style="font-size:14pt;color:#FF0000"> Gateway &amp; co</span><br/><i><u data-u="dbl">v2</u></i></p><ul><li style="margin-left:22.5pt;text-indent:-22.5pt" data-char="•" data-bu-font="'Arial'" lang="en-US">bullet</li></ul>"##,
    );
    assert_eq!(
        para_xml(&f, 0),
        r##"<a:p><a:pPr lvl="1"><a:buNone/></a:pPr><a:r><a:rPr lang="en-US" b="1"/><a:t>API</a:t></a:r><a:r><a:rPr lang="en-US" sz="1400"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:rPr><a:t> Gateway &amp; co</a:t></a:r><a:br><a:rPr lang="en-US"/></a:br><a:r><a:rPr lang="en-US" i="1" u="dbl"/><a:t>v2</a:t></a:r></a:p>"##
    );
}

#[test]
fn set_new_body_and_shrink() {
    let f = Fake::new(&[&sp("")]);
    must_set(&f, "Cache");
    let want = "<p:txBody><a:bodyPr/><a:p><a:r><a:t>Cache</a:t></a:r></a:p></p:txBody>";
    assert!(f.xml(0).contains(want), "{}", f.xml(0));
    // The one empty paragraph is paired with the first; it shows no
    // alignment, so algn goes and with it the whole pPr, and its runs.
    let g = Fake::new(&[&sp(DIAGRAM_BODY)]);
    must_set(&g, "");
    assert_eq!(para_xml(&g, 0), "<a:p/>");
}

#[test]
fn set_multi_branch() {
    let choice = sp(DIAGRAM_BODY);
    let fallback = choice.replacen(
        r#"lang="en-US" b="1""#,
        r#"lang="en-US" altLang="en-GB" b="1""#,
        1,
    );
    let f = Fake::new(&[&choice, &fallback]);
    let h = r##"<p lang="en-US"><b>API!</b></p><ul><li style="margin-left:22.5pt;text-indent:-22.5pt" data-char="•" data-bu-font="'Arial'" lang="en-US">bullet</li></ul>"##;
    must_set(&f, h);
    assert_eq!((f.html(0).as_str(), f.html(1).as_str()), (h, h));
    // Branch 1 carries its own rPr.
    assert!(
        f.xml(1)
            .contains(r#"lang="en-US" altLang="en-GB" b="1"/><a:t>API!"#),
        "{}",
        f.xml(1)
    );
}

/// Read shows the projected branch, so sending its html back touches no
/// branch, even when another branch shows something else: an equation with
/// a picture fallback, and a choice and fallback of different text.
#[test]
fn set_identity_keeps_other_branches() {
    let math = r##"<p:txBody><a:bodyPr wrap="none"/><a:lstStyle/><a:p><a:pPr/><a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara></a14:m><a:endParaRPr lang="en-US"/></a:p></p:txBody>"##;
    let picture = r##"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:noFill/></a:rPr><a:t> </a:t></a:r></a:p></p:txBody>"##;
    let choice = r##"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr lvl="0" indent="0" marL="0"><a:buNone/></a:pPr><a:r><a:rPr/><a:t>From the unsupported choice</a:t></a:r></a:p></p:txBody>"##;
    let fallback = choice.replacen("the unsupported choice", "the fallback", 1);
    for (choice, fallback) in [(math, picture), (choice, fallback.as_str())] {
        let f = Fake::new(&[&sp(choice), &sp(fallback)]);
        let before = (f.xml(0), f.xml(1));
        set(&f, &f.html(0)).unwrap();
        assert_eq!((f.replaces.get(), (f.xml(0), f.xml(1))), (0, before));
    }
}

#[test]
fn set_errors() {
    let f = Fake::new(&[&sp(DIAGRAM_BODY)]);
    let fails = |f: &Fake, h: &str, want: gostd::Error| {
        let err = set(f, h).expect_err(h);
        assert!(err.is(&want), "{h}: {err}");
    };
    fails(&f, r#"<p data-bullet="picture">x</p>"#, err_inexpressible());
    fails(
        &f,
        r#"<p><span data-fill="gradFill">x</span></p>"#,
        err_inexpressible(),
    );
    fails(&f, "<p>x</b>", err_grammar());
    assert_eq!(f.replaces.get(), 0, "a failed set wrote");
    let math = r#"<p:txBody><a:bodyPr/><a:p><mc:AlternateContent><mc:Choice Requires="a14"><a14:m/></mc:Choice><mc:Fallback><a:r><a:t>x²</a:t></a:r></mc:Fallback></mc:AlternateContent></a:p></p:txBody>"#;
    let g = Fake::new(&[&sp(math)]);
    fails(&g, "<p>y</p>", err_unsupported());
    set(&g, "<p></p><p>y</p>").unwrap();
}

/// A data-fill run may stay where it is.
#[test]
fn set_keeps_uncreatable_properties() {
    let f = Fake::new(&[&sp(
        "<p:txBody><a:bodyPr/><a:p><a:r><a:rPr><a:gradFill/></a:rPr><a:t>g</a:t></a:r><a:r><a:t>x</a:t></a:r></a:p></p:txBody>",
    )]);
    must_set(&f, r#"<p><span data-fill="gradFill">g</span>y</p>"#);
    let want = "<a:r><a:rPr><a:gradFill/></a:rPr><a:t>g</a:t></a:r><a:r><a:t>y</a:t></a:r>";
    assert!(f.xml(0).contains(want), "{}", f.xml(0));
}

#[test]
fn replaces() {
    let f = Fake::new(&[&sp(DIAGRAM_BODY)]);
    let before = f.xml(0);
    assert_eq!(replace_text(&f, "Gateway", "Proxy", false, 0).unwrap(), 1);
    assert_eq!(
        f.xml(0),
        before.replacen("> Gateway &amp; co<", "> Proxy &amp; co<", 1)
    );
    // Spanning two runs: merged into the first, keeping its formatting.
    assert_eq!(replace_text(&f, "PI Pro", "pp", false, 0).unwrap(), 1);
    let want = r#"<a:r><a:rPr lang="en-US" b="1"/><a:t>Appxy &amp; co</a:t></a:r><a:br>"#;
    assert!(f.xml(0).contains(want), "{}", f.xml(0));
    for (find, want) in [
        ("zzz", err_no_match()),
        ("l", err_many_matches()),
        ("co\x0bv2", err_crossing()),
        ("v2\nbul", err_crossing()),
    ] {
        let err = replace_text(&f, find, "x", false, 0).unwrap_err();
        assert!(err.is(&want), "{find:?}: {err}");
    }
    assert!(replace_text(&f, "", "x", false, 0).is_err());
    let writes = f.replaces.get();
    assert_eq!(replace_text(&f, "bullet", "bullet", false, 0).unwrap(), 1);
    assert_eq!(f.replaces.get(), writes, "self replace wrote");
    let err = replace_text(&f, "l", "L", false, 3).unwrap_err();
    assert_eq!(
        err.to_string(),
        r#""l" occurs 2 times, so there is no occurrence 3"#
    );
    assert_eq!(replace_text(&f, "l", "L", true, 0).unwrap(), 2);
    assert!(f.html(0).contains("buLLet"), "{}", f.html(0));
}

/// A line feed in html is a space, in a text of any origin but one that
/// holds line feeds itself: that one keeps those sent back, and an edit of
/// one line does not join the others.
#[test]
fn set_writes_line_feeds_as_spaces() {
    let body = |s: &str| {
        sp(&format!(
            "<p:txBody><a:bodyPr/><a:p><a:r><a:t>{s}</a:t></a:r></a:p></p:txBody>"
        ))
    };
    for (old, html, want) in [
        (
            body("x"),
            "<p>a\nb<br/>c</p>\n<p><b>\r\nd</b></p>",
            "<p>a b<br/>c</p><p><b> d</b></p>",
        ),
        (body("a b"), "<p>a\nb</p>", "<p>a b</p>"),
        (sp(""), "<p>a\nb</p>", "<p>a b</p>"),
        (
            body("one\ntwo\nthree"),
            "<p>one\n2\nthree</p>",
            "<p>one\n2\nthree</p>",
        ),
    ] {
        let f = Fake::new(&[&old]);
        set(&f, html).unwrap();
        assert_eq!(f.html(0), want, "{html:?}");
    }
    let f = Fake::new(&[&body("one\ntwo")]);
    set(&f, &f.html(0)).unwrap();
    assert_eq!(f.replaces.get(), 0);
}

/// A line feed in the replacement is an a:br with the run's formatting; no
/// empty run is left beside one, and a line feed the text already held
/// keeps its bytes.
#[test]
fn replace_writes_line_breaks() {
    let run = |s: &str| format!(r#"<a:r><a:rPr i="1"/><a:t>{s}</a:t></a:r>"#);
    let br = r#"<a:br><a:rPr i="1"/></a:br>"#;
    let para = |inner: &str| {
        sp(&format!(
            "<p:txBody><a:bodyPr/><a:p>{inner}</a:p></p:txBody>"
        ))
    };
    let (one, two) = (run("one"), run("one two three"));
    let cases = [
        (&two, "two", "a\nb", run("one a") + br + &run("b three")),
        (
            &two,
            "two",
            "a\r\nb\n\nc",
            run("one a") + br + &run("b") + br + br + &run("c three"),
        ),
        (&one, "one", "\n", br.into()),
        (&one, "one", "", r#"<a:r><a:rPr i="1"/><a:t/></a:r>"#.into()),
        (
            &run("x-x"),
            "x",
            "\ny",
            br.to_string() + &run("y-") + br + &run("y"),
        ),
        (&run("a\nb c"), "c", "d\ne", run("a\nb d") + br + &run("e")),
        (
            &(run("ab") + &run("cd")),
            "bc",
            "\n",
            run("a") + br + &run("d"),
        ),
        (
            &"<a:r><a:t>x</a:t></a:r>".into(),
            "x",
            "1\n2",
            "<a:r><a:t>1</a:t></a:r><a:br/><a:r><a:t>2</a:t></a:r>".into(),
        ),
        (
            &r#"<a:r xmlns:q="u:q"><a:rPr q:v="1"/><a:t>x</a:t></a:r>"#.into(),
            "x",
            "\n",
            r#"<a:br xmlns:q="u:q"><a:rPr q:v="1"/></a:br>"#.into(),
        ),
    ];
    for (old, find, with, want) in cases {
        let f = Fake::new(&[&para(old)]);
        replace_text(&f, find, with, true, 0).unwrap();
        assert_eq!(f.xml(0), para(&want), "{find:?} by {with:?}");
    }
}

#[test]
fn replace_keeps_fields() {
    let f = Fake::new(&[&sp(
        r#"<p:txBody><a:bodyPr/><a:p><a:r><a:t>Slide </a:t></a:r><a:fld id="{1}" type="slidenum"><a:t>3</a:t></a:fld><a:r><a:t> of 9</a:t></a:r></a:p></p:txBody>"#,
    )]);
    let err = replace_text(&f, "e 3", "x", false, 0).unwrap_err();
    assert!(err.is(&err_crossing()), "{err}");
    replace_text(&f, "9", "10", false, 0).unwrap();
    let want =
        r#"<a:fld id="{1}" type="slidenum"><a:t>3</a:t></a:fld><a:r><a:t> of 10</a:t></a:r>"#;
    assert!(f.xml(0).contains(want), "{}", f.xml(0));
}

#[test]
fn replace_needs_equal_counts_in_branches() {
    let one = sp(DIAGRAM_BODY);
    let f = Fake::new(&[&one, &one.replacen("bullet", "bullet bullet", 1)]);
    assert!(replace_text(&f, "bullet", "b", true, 0).is_err());
}

/// A typeface and a scheme colour whose stored names hold CSS syntax show
/// as one name each, and the typeface shown writes nothing when it is set
/// again.
#[test]
fn odd_names() {
    let run = |pr: &str| {
        sp(&format!(
            "<p:txBody><a:bodyPr/><a:p><a:r><a:rPr>{pr}</a:rPr><a:t>a</a:t></a:r></a:p></p:txBody>"
        ))
    };
    let f = Fake::new(&[&run(
        r#"<a:solidFill><a:schemeClr val="accent1);x:y("/></a:solidFill>"#,
    )]);
    assert_eq!(
        f.html(0),
        r#"<p><span data-color="accent1);x:y( #?">a</span></p>"#
    );
    let f = Fake::new(&[&run(r#"<a:latin typeface="Q\'&#10;;x:y"/>"#)]);
    let (before, h) = (f.xml(0), f.html(0));
    assert_eq!(
        h,
        r#"<p><span style="font-family:'Q\\\'\a ;x:y'">a</span></p>"#
    );
    must_set(&f, &h);
    assert_eq!((f.replaces.get(), f.xml(0)), (0, before));
}

/// A new paragraph takes the a:pPr of the paragraph kept or rewritten
/// before it, else of the first after it.
#[test]
fn set_new_paragraph_takes_nearest() {
    let old = |align: &str, s: &str| {
        format!(r#"<a:p><a:pPr fontAlgn="{align}"/><a:r><a:t>{s}</a:t></a:r></a:p>"#)
    };
    let olds = old("t", "first") + &old("ctr", "second one") + &old("b", "third");
    let f = Fake::new(&[&sp(&format!("<p:txBody><a:bodyPr/>{olds}</p:txBody>"))]);
    must_set(
        &f,
        "<p>x</p><p>y</p><p>first</p><p>z</p><p>second two</p><p>v</p><p>w</p><p>third</p><p>u</p>",
    );
    let got: Vec<String> = f.body(0).elements()[1..]
        .iter()
        .map(|&p| match pptx_derive::child(p, DML, "pPr") {
            Some(pr) => pr.attr("fontAlgn").unwrap_or_default().into_owned(),
            None => "-".into(),
        })
        .collect();
    assert_eq!(got.join(" "), "t t t t ctr ctr ctr b b");
}

/// Matches that share runs, one after another.
#[test]
fn replace_all_across_runs() {
    for (runs, find, with, want) in [
        ("abab", "ab", "x", "xx"),
        ("-ab-ab-", "ab", "xyz", "-xyz-xyz-"),
        ("a|b", "ab", "x", "x"),
        ("1a|b2a|b3", "ab", "x", "1x2x3"),
        ("1a|b2|3a|b4", "ab", "x", "1x2|3x4"),
        ("ab|ab", "ab", "", "|"),
        ("1a|bc|2abc3a||b|c4|abc", "abc", "<&>", "1<&>|2<&>3<&>4|<&>"),
        ("aa|aa|a", "aaa", "b", "ba|a"),
    ] {
        let texts = runs.replace('|', "</a:t></a:r><a:r><a:t>");
        let f = Fake::new(&[&sp(&format!(
            "<p:txBody><a:bodyPr/><a:p><a:r><a:t>{texts}</a:t></a:r></a:p></p:txBody>"
        ))]);
        replace_text(&f, find, with, true, 0).unwrap();
        let p = pptx_derive::child(f.body(0), DML, "p").unwrap();
        let got: Vec<String> = p
            .elements_seq()
            .map(|r| pptx_derive::child(r, DML, "t").unwrap().text().into_owned())
            .collect();
        assert_eq!(got.join("|"), want, "{runs}");
    }
}
