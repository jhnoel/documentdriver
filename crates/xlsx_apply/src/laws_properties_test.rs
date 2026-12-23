//! The laws of the workbook's core properties.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use gostd::strconv::quote;
use laws::{Suite, Target, TempDir};
use ooxml_ctypes as ctypes;
use std::collections::BTreeMap;
use std::rc::Rc;
use xlsx_ops::{CommentSet, DocumentSetProperties, at_cell};

/// WRITABLE are the properties document.set_properties writes, in the
/// order Office writes them.
const WRITABLE: [&str; 7] = [
    "title",
    "subject",
    "creator",
    "keywords",
    "description",
    "category",
    "content_status",
];

/// props_set is document.set_properties setting key to v.
fn props_set(key: &str, v: &str) -> DocumentSetProperties {
    let mut o = DocumentSetProperties::default();
    let field = match key {
        "title" => &mut o.title,
        "subject" => &mut o.subject,
        "creator" => &mut o.creator,
        "keywords" => &mut o.keywords,
        "description" => &mut o.description,
        "category" => &mut o.category,
        "content_status" => &mut o.content_status,
        _ => panic!("{key} is not a writable property"),
    };
    *field = Some(v.into());
    o
}

/// workbook_props returns the summary's properties of the workbook at path
/// and the part that holds them (None for none).
fn workbook_props(path: &str) -> gostd::Result<(BTreeMap<&'static str, String>, Option<String>)> {
    let data = file_bytes(path);
    let rels = opc::open_bytes(&data, opc::default_limits())?.rels("/")?;
    let core = rels
        .all()
        .into_iter()
        .find(|r| !r.external() && r.type_ == ctypes::REL_METADATA_CORE_PROPERTIES);
    let part = core.map(|r| rels.target_part(&r)).transpose()?;
    Ok((
        xlsx_read::workbook(&data, &Default::default())?.properties,
        part,
    ))
}

/// properties_suite is document.set_properties's laws: one target per
/// writable property the summary shows, its part the core properties part
/// (the only part a value change writes).
fn properties_suite() -> Suite<'static, String, LawOp> {
    Suite {
        name: "document.set_properties".into(),
        read: Box::new(|path| {
            let (props, Some(part)) = workbook_props(path)? else {
                return Ok(Vec::new());
            };
            let target = |key: &str| Target {
                part: part.clone(),
                addr: key.into(),
            };
            Ok(WRITABLE
                .iter()
                .filter_map(|key| Some((target(key), props.get(key)?.clone())))
                .collect())
        }),
        show: Box::new(|v| quote(v)),
        set: Box::new(|t, v| law_op(props_set(&t.addr, v))),
        vary: Box::new(|rng, _, cur| format!("{cur}\tlaw & <{}>", rng.int_n(10000))),
        apply: Box::new(law_apply),
        refused: Box::new(|_| false),
        units: Rc::new(xlsx_edit::Units),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| {
            law_op(CommentSet {
                at: at_cell("'dd no such sheet'!A1"),
                text: "x".into(),
            })
        }),
        undo: None,
        sticky: None,
        budget: 0,
    }
}

/// props_book is a one-sheet workbook with no core properties part.
fn props_book() -> Book {
    let sheet = Sheet {
        name: "S".into(),
        rows: r#"<row r="1"><c r="A1"><v>1</v></c></row>"#.into(),
        ..Default::default()
    };
    Book {
        sheets: vec![sheet],
        ..Default::default()
    }
}

/// A workbook without core properties gets the part (its Override and
/// package relationship) and every writable property, read shows them, and
/// the laws hold on the result.
#[test]
fn laws_set_properties() {
    let dir = TempDir::new();
    let (src, out) = (
        props_book().write(&dir, "in.xlsx").unwrap(),
        dir.file("props.xlsx"),
    );
    let all = DocumentSetProperties {
        title: text("T"),
        subject: text("S"),
        creator: text("C"),
        keywords: text("K"),
        description: text("D"),
        category: text("G"),
        content_status: text("Draft"),
    };
    let got = law_run(&src, &out, &[law_op(all)]).unwrap();
    assert_eq!(
        got.parts,
        ["/[Content_Types].xml", "/_rels/.rels", "/docProps/core.xml"]
    );
    let core = opc::open_bytes(&file_bytes(&out), opc::default_limits())
        .unwrap()
        .part("/docProps/core.xml")
        .unwrap();
    assert_eq!(
        core.content_type().unwrap(),
        ctypes::CT_PACKAGE_CORE_PROPERTIES
    );
    let want = WRITABLE
        .into_iter()
        .zip(["T", "S", "C", "K", "D", "G", "Draft"].map(String::from))
        .collect();
    let mut got = workbook_props(&out).unwrap().0;
    assert!(got.remove("modified").is_some());
    assert_eq!(got, want);
    let rep = properties_suite().check(&out, 61);
    let enough = rep.inverse_ok == 7
        && rep.identity_plans == 1
        && rep.atomic_plans > 0
        && rep.sequence_pairs > 0;
    assert!(enough, "laws exercised too little: {rep:?}");
}
