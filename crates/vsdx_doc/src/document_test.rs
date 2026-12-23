//! The leaf tests of the Go package, on the drawings of testdata/vsdx.
use crate::fixture_test::package;
use crate::*;
use std::collections::BTreeMap;
use std::rc::Rc;

/// fixture opens the drawing called name.
fn fixture(name: &str) -> Rc<Document> {
    open(&package(name, &[])).unwrap()
}

/// notes returns d's notes as "at: reason".
fn notes(d: &Document) -> Vec<String> {
    d.notes
        .borrow()
        .iter()
        .map(|n| format!("{}: {}", n.at, n.reason))
        .collect()
}

/// check_v1_pages checks the one page of V1 (also V11's and V12a's).
fn check_v1_pages(d: &Document) {
    let pages = d.pages.borrow();
    assert_eq!(pages.len(), 1);
    let p = &pages[0];
    assert_eq!(
        (p.id, p.name.as_str(), p.name_u.as_str()),
        (0, "Page-1", "Page-1")
    );
    assert_eq!((p.background, p.back_page, p.has_back), (false, 0, false));
    assert_eq!(p.part, "/visio/pages/page1.xml");
    assert!(p.page_sheet.is_some());
}

#[test]
fn open_v1() {
    let d = fixture("v1-minimal");
    assert_eq!((d.kind.get(), d.macro_.get()), (DRAWING, false));
    assert_eq!(*d.part.borrow(), "/visio/document.xml");
    check_v1_pages(&d);
    assert!(d.masters.borrow().is_empty());
    assert!(notes(&d).is_empty(), "{:?}", notes(&d));
}

#[test]
fn open_v2_masters() {
    let d = fixture("v2-master");
    let got: Vec<_> = d
        .masters
        .borrow()
        .iter()
        .map(|m| {
            assert!(m.page_sheet.is_some());
            (
                m.id,
                m.name.clone(),
                m.unique_id.clone(),
                m.base_id.clone(),
                m.part.clone(),
            )
        })
        .collect();
    let want = [
        (2, "Process", "/visio/masters/master1.xml"),
        (3, "Pair", "/visio/masters/master2.xml"),
    ]
    .map(|(id, name, part)| {
        let unique = format!("{{00000000-0000-0000-0000-00000000000{id}}}");
        let base = format!("{{00000000-0000-0000-0000-0000000000B{id}}}");
        (id, name.to_string(), unique, base, part.to_string())
    });
    assert_eq!(got, want);
    assert_eq!(d.master(3).unwrap().name, "Pair");
    assert!(d.master(99).is_none());
    assert_eq!(d.master_contents(2).unwrap(), d.master_contents(2).unwrap());
    let err = d.master_contents(99).unwrap_err().to_string();
    assert_eq!(err, "vsdx: master99: no such master");
}

#[test]
fn open_v8_pages() {
    let d = fixture("v8-pages");
    let ids: Vec<u32> = d.pages.borrow().iter().map(|p| p.id).collect();
    assert_eq!(ids, [0, 1, 3]);
    let p = d.page(0).unwrap();
    assert_eq!((p.back_page, p.has_back), (3, true));
    assert!(d.page(3).unwrap().background);
}

/// Page 4 has no part and a note; two pages share ID 5 and both stay.
#[test]
fn open_v10_defects() {
    let d = fixture("v10-defects");
    let pages = d.pages.borrow().clone();
    assert_eq!(pages.len(), 5);
    assert_eq!((pages[2].id, pages[2].part.as_str()), (4, ""));
    assert!(
        notes(&d).contains(&"page4: no part".to_string()),
        "{:?}",
        notes(&d)
    );
    let err = d.page_contents(Some(&pages[2])).unwrap_err().to_string();
    assert_eq!(err, "vsdx: page4 has no part");
    let twin = d.page(5).unwrap();
    assert_eq!(
        (twin.name.as_str(), twin.part.as_str()),
        ("Twin", "/visio/pages/page4.xml")
    );
    assert_eq!((pages[4].id, pages[4].name.as_str()), (5, "Twin-2"));
    assert_eq!(pages[4].part, "/visio/pages/page5.xml");
    assert!(d.page(99).is_none());
}

#[test]
fn open_v11_and_v12() {
    let d = fixture("v11-ns2011");
    assert_eq!(d.kind.get(), DRAWING);
    check_v1_pages(&d);
    assert!(notes(&d).is_empty(), "{:?}", notes(&d));
    let d = fixture("v12-vsdm");
    assert_eq!((d.kind.get(), d.macro_.get()), (DRAWING, true));
    check_v1_pages(&d);
    let d = fixture("v12-stencil");
    assert_eq!((d.kind.get(), d.macro_.get()), (STENCIL, false));
    assert!(d.pages.borrow().is_empty());
    let m = d.masters.borrow()[0].clone();
    assert_eq!(
        (m.id, m.name.as_str(), m.part.as_str()),
        (2, "Box", "/visio/masters/master1.xml")
    );
}

/// v1_colors are the ColorEntry values of V1.
fn v1_colors() -> BTreeMap<i64, String> {
    BTreeMap::from([(24, "#7F7F7F".to_string()), (25, "#5B9BD5".to_string())])
}

#[test]
fn styles_v1() {
    let d = fixture("v1-minimal");
    assert_eq!(*d.face_names.borrow(), ["Calibri", "Arial"]);
    assert_eq!(*d.colors.borrow(), v1_colors());
    let styles = d.styles.borrow();
    assert_eq!(styles.keys().copied().collect::<Vec<_>>(), [0, 1, 3, 6]);
    assert_eq!((styles[&3].line_style, styles[&3].has_line), (6, true));
    assert!(!styles[&0].has_line);
    assert!(!d.recalc.get());
}

#[test]
fn styles_defects() {
    let document = "visio/document.xml";
    let dup = "<StyleSheet ID='3' NameU='Dup' Name='Dup'/></StyleSheets>";
    let d = open(&package("v1-minimal", &[(document, "</StyleSheets>", dup)])).unwrap();
    assert_eq!(d.styles.borrow().len(), 4);
    assert_eq!(d.styles.borrow()[&3].name_u, "Normal");
    assert_eq!(
        notes(&d),
        ["/visio/document.xml: duplicate style sheet id 3"]
    );
    let low = "<ColorEntry IX='3' RGB='#000000'/></Colors>";
    let d = open(&package("v1-minimal", &[(document, "</Colors>", low)])).unwrap();
    assert_eq!(*d.colors.borrow(), v1_colors());
    assert_eq!(notes(&d), ["/visio/document.xml: color entry IX below 24"]);
}

#[test]
fn custom_recalc() {
    let custom = r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="2" name="RecalcDocument"><vt:bool>true</vt:bool></property></Properties>"#;
    let rel = format!(
        r#"<Relationship Id="rId99" Type="{}" Target="docProps/custom.xml"/></Relationships>"#,
        ooxml_ctypes::REL_CUSTOM_PROPERTIES
    );
    let edits = [
        ("docProps/custom.xml", "", custom),
        ("_rels/.rels", "</Relationships>", rel.as_str()),
    ];
    let d = open(&package("v1-minimal", &edits)).unwrap();
    assert!(d.recalc.get(), "{:?}", notes(&d));
}

#[test]
fn colors_v1() {
    let d = fixture("v1-minimal");
    for (v, want) in [
        ("#4472c4", Some("#4472C4")),
        ("24", Some("#7F7F7F")),
        ("25", Some("#5B9BD5")),
        ("0", Some("#000000")),
        ("1", Some("#FFFFFF")),
        ("2", Some("#FF0000")),
        ("4", Some("#0000FF")),
        ("26", None),
        ("255", None),
        ("Themed", None),
        ("", None),
        (" 1", None),
        ("-1", None),
    ] {
        assert_eq!(d.color(v).as_deref(), want, "{v}");
    }
}
