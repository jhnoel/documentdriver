use crate::fake_test::{Fake, sp};
use crate::*;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

fn strs(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

#[test]
fn pair_gap_aligns_by_text() {
    let cases: [(&[&str], &[&str], &[[usize; 2]]); 4] = [
        (&["a", "b"], &["x", "y"], &[[0, 0], [1, 1]]),
        // Inserted after the first and every paragraph edited: aligned by
        // text.
        (
            &["Notification", "Staff", "Data"],
            &["Notification x", "new", "Staff x", "Data x"],
            &[[0, 0], [1, 2], [2, 3]],
        ),
        // One deleted.
        (
            &["alpha", "beta", "gamma"],
            &["alpha!", "gamma!"],
            &[[0, 0], [2, 1]],
        ),
        // Nothing alike: no pairs.
        (&["aaa"], &["xyz", "qrs"], &[]),
    ];
    for (olds, news, want) in cases {
        assert_eq!(
            pair_gap(&strs(olds), &strs(news)),
            want,
            "{olds:?} {news:?}"
        );
    }
}

#[test]
fn lcs_keeps_order() {
    assert_eq!(
        lcs(&strs(&["a", "b", "c", "d"]), &strs(&["a", "c", "x", "d"])),
        [[0, 0], [2, 1], [3, 3]]
    );
    assert_eq!(lcs(&strs(&["a", "a"]), &strs(&["a"])), [[0, 0]]);
}

#[test]
fn decimals_round_trip() {
    for (v, scale, s) in [
        (150000, 3, "150"),
        (90500, 3, "90.5"),
        (-50, 2, "-0.5"),
        (0, 2, "0"),
        (5, 3, "0.005"),
    ] {
        assert_eq!(decimal(v, scale), s);
        assert_eq!(undecimal(s, scale), Some(v));
    }
    assert_eq!(decimal(i64::MIN, 0), "--9223372036854775808");
    for s in [
        "",
        ".",
        "-",
        "1.2.3",
        "1.2345",
        "+1",
        "1e3",
        "123456789012345678",
        "é",
    ] {
        assert_eq!(undecimal(s, 3), None, "{s}");
    }
}

fn run(text: &str, lang: &str) -> Run {
    Run {
        text: text.into(),
        fmt: Fmt {
            lang: lang.into(),
            ..Fmt::default()
        },
        ..Run::default()
    }
}

#[test]
fn canonical_merges_what_html_cannot_show() {
    let bold = Run {
        text: String::new(),
        fmt: Fmt {
            b: "on".into(),
            ..Fmt::default()
        },
        ..Run::default()
    };
    let br = Run {
        br: true,
        ..Run::default()
    };
    let runs = [
        run("a", "en"),
        run("", "de"),
        run("b", "en"),
        run("c", "de"),
        bold.clone(),
        br.clone(),
        run("d", "de"),
    ];
    assert_eq!(
        canonical(&runs),
        [run("ab", "en"), run("c", "de"), bold, br, run("d", "de")]
    );
}

#[test]
fn attributes_are_placed_in_schema_order() {
    let mut e = ElemEdit {
        name: "a:rPr".into(),
        attr_order: R_PR_ATTRS,
        ..ElemEdit::default()
    };
    for (n, v) in [
        ("b", "1"),
        ("lang", "en\t<\"&"),
        ("sz", "1200"),
        ("b", "0"),
        ("sz", ""),
    ] {
        e.set_attr(n, v);
    }
    assert_eq!(
        String::from_utf8(e.bytes()).unwrap(),
        "<a:rPr lang=\"en&#9;&lt;&quot;&amp;\" b=\"0\"/>"
    );
    e.set_attr("b", "");
    e.set_attr("lang", "");
    assert!(e.bytes().is_empty());
}

#[test]
fn set_refuses_deleting_hidden_content() {
    let f = Fake::new(&[&sp(
        r#"<p:txBody><a:bodyPr/><a:p><mc:AlternateContent><mc:Choice Requires="a14"><a14:m/></mc:Choice><mc:Fallback><a:r><a:t>x²</a:t></a:r></mc:Fallback></mc:AlternateContent></a:p><a:p><a:r><a:t>a</a:t></a:r></a:p></p:txBody>"#,
    )]);
    let err = set(&f, "<p>a</p>").unwrap_err();
    assert!(err.is(&err_unsupported()), "{err}");
    set(&f, "<p></p><p>b</p><p>c</p>").unwrap();
    assert!(f.xml(0).contains("<a14:m/>"), "{}", f.xml(0));
}

#[test]
fn a_system_colour_keeps_last_clr() {
    let f = Fake::new(&[&sp(
        "<p:txBody><a:bodyPr/><a:p><a:r><a:t>x</a:t></a:r></a:p></p:txBody>",
    )]);
    set(
        &f,
        r#"<span style="color:#000000" data-color="sys:windowText #000000">x</span>"#,
    )
    .unwrap();
    assert!(
        f.xml(0)
            .contains(r#"<a:sysClr val="windowText" lastClr="000000"/>"#),
        "{}",
        f.xml(0)
    );
}

/// Writes the paragraph properties into an existing pPr: shown properties
/// set as the HTML says, the rest kept, in schema order.
#[test]
fn paragraph_formatting_is_written_in_schema_order() {
    let f = Fake::new(&[&sp(
        r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr marL="285750" indent="-285750" fontAlgn="base"><a:buFont typeface="Arial" charset="0"/><a:buChar char="•"/><a:defRPr sz="1200"/></a:pPr><a:r><a:rPr lang="en-US"/><a:t>x</a:t></a:r></a:p></p:txBody>"#,
    )]);
    let h = r#"<ul><li style="line-height:90%;margin-bottom:6pt;margin-left:22.5pt;text-indent:-22.5pt" data-char="•" data-bu-font="'Arial'" data-bu-size="80%" data-bu-color="text" data-tabs="72pt:r" lang="en-US">x</li></ul>"#;
    set(&f, h).unwrap();
    let want = r#"<a:p><a:pPr marL="285750" indent="-285750" fontAlgn="base"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:spcAft><a:spcPts val="600"/></a:spcAft><a:buClrTx/><a:buSzPct val="80000"/><a:buFont typeface="Arial" charset="0"/><a:buChar char="•"/><a:tabLst><a:tab pos="914400" algn="r"/></a:tabLst><a:defRPr sz="1200"/></a:pPr><a:r><a:rPr lang="en-US"/><a:t>x</a:t></a:r></a:p>"#;
    assert!(f.xml(0).contains(want), "{}", f.xml(0));
    // Writing it again is a no-op.
    set(&f, h).unwrap();
    assert_eq!(f.replaces.get(), 1);
}

/// FakeRels is an in-memory relationships part: id to target and mode.
struct FakeRels {
    rels: RefCell<BTreeMap<String, (String, bool)>>,
    pruned: RefCell<Vec<String>>,
}

impl Ctx for FakeRels {
    fn color(&self, _: &str, _: Option<Node>) -> Option<String> {
        Some(String::new())
    }
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        self.rels.borrow().get(rid).cloned()
    }
}

impl Rels for FakeRels {
    fn hyperlink(&self, target: &str) -> gostd::Result<String> {
        let mut rels = self.rels.borrow_mut();
        if let Some((id, _)) = rels.iter().find(|(_, v)| v.0 == target && v.1) {
            return Ok(id.clone());
        }
        let id = format!("rId{}", rels.len() + 1);
        rels.insert(id.clone(), (target.into(), true));
        Ok(id)
    }
    fn prune(&self, rids: &[String]) -> gostd::Result<()> {
        self.pruned.borrow_mut().extend_from_slice(rids);
        Ok(())
    }
}

#[test]
fn links_are_added_reused_and_removed() {
    let xml = sp(
        r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" dirty="0"><a:hlinkClick r:id="rId1"/></a:rPr><a:t>old</a:t></a:r><a:r><a:rPr lang="en-US"/><a:t> plain</a:t></a:r></a:p></p:txBody>"#,
    );
    let f = Fake::new(&[&xml.replace(
        "<p:sp ",
        r#"<p:sp xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
    )]);
    let rels = Rc::new(FakeRels {
        rels: RefCell::new(BTreeMap::from([(
            "rId1".to_string(),
            ("https://old.test/".to_string(), true),
        )])),
        pruned: RefCell::default(),
    });
    let shown = || render(&read_body_with(f.body(0), Some(&*rels)));
    let set = |h: &str| set_with(&f, h, Some(rels.clone()));
    assert_eq!(
        shown(),
        r#"<p lang="en-US"><a href="https://old.test/">old</a> plain</p>"#
    );
    // A new link on the second run: a new relationship, the old one kept.
    let h = r#"<p lang="en-US"><a href="https://old.test/">old</a><a href="https://new.test/" title="New"> plain</a></p>"#;
    set(h).unwrap();
    assert_eq!(shown(), h);
    let want =
        r#"<a:rPr lang="en-US"><a:hlinkClick r:id="rId2" tooltip="New"/></a:rPr><a:t> plain</a:t>"#;
    assert!(f.xml(0).contains(want), "{}", f.xml(0));
    // Linking the first run to the same target as the second reuses its
    // relationship; rId1 is offered for pruning.
    let h = r#"<p lang="en-US"><a href="https://new.test/" title="New">old plain</a></p>"#;
    set(h).unwrap();
    assert_eq!(shown(), h);
    assert!(!f.xml(0).contains("rId1"), "{}", f.xml(0));
    assert_eq!(rels.rels.borrow().len(), 2);
    assert!(rels.pruned.borrow().contains(&"rId1".to_string()));
    // Removing the link.
    set(r#"<p lang="en-US">old plain</p>"#).unwrap();
    assert!(!f.xml(0).contains("hlinkClick"), "{}", f.xml(0));
    // A link HTML cannot create is refused.
    let err =
        set(r##"<p><a href="#" data-href="ppaction://hlinkshowjump?jump=nextslide">x</a></p>"##)
            .unwrap_err();
    assert!(
        err.to_string().contains(": invalid_operation html: "),
        "{err}"
    );
    // Without the part's relationships, no link can be created.
    let err = crate::set(&f, r#"<p><a href="https://x.test/">x</a></p>"#).unwrap_err();
    assert!(err.is(&err_inexpressible()), "{err}");
}

/// A run size that is not a finite number is not shown, and sending the
/// shown text back writes nothing.
#[test]
fn size_not_finite_is_not_shown() {
    let plain = "<p>t</p>";
    for (sz, want) in [
        ("NaN", plain),
        ("Inf", plain),
        ("-inf", plain),
        ("big", plain),
        ("1250", r#"<p><span style="font-size:12.5pt">t</span></p>"#),
    ] {
        let f = Fake::new(&[&sp(&format!(
            r#"<p:txBody><a:bodyPr/><a:p><a:r><a:rPr sz="{sz}"/><a:t>t</a:t></a:r></a:p></p:txBody>"#
        ))]);
        assert_eq!(f.html(0), want, "{sz}");
        set(&f, want).unwrap();
        assert_eq!(f.replaces.get(), 0, "{sz}");
    }
}
