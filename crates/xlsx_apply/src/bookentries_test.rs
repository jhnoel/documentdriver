//! What plans write to the workbook's entries: names, sheets and their
//! relationships.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet, parts};
use laws::TempDir;
use ooxml_ctypes as ctypes;
use std::collections::BTreeMap;
use xlsx_ops::*;
use xlsx_sml::{NS_MAIN, NS_REL, NS_REL_STRICT, NS_STRICT};

/// entries_run applies ops to book, whose parts change rewrites first, and
/// returns the output's parts.
fn entries_run(
    book: &Book,
    change: impl Fn(&str, String) -> String,
    ops: &[LawOp],
) -> gostd::Result<BTreeMap<String, String>> {
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    let members: Vec<opc::ZipMember> = parts(&book.bytes()?)?
        .into_iter()
        .map(|(name, body)| opc::ZipMember {
            body: change(&name, text(body)),
            name,
        })
        .collect();
    let dir = TempDir::new();
    let (src, dst) = (dir.file("in.xlsx"), dir.file("out.xlsx"));
    std::fs::write(&src, opc::build_zip(&members)?)?;
    law_run(&src, &dst, ops)?;
    let out = parts(&file_bytes(&dst))?;
    Ok(out.into_iter().map(|(name, b)| (name, text(b))).collect())
}

/// add_sheet is a sheet.add of name.
fn add_sheet(name: &str) -> LawOp {
    law_op(SheetAdd {
        name: name.into(),
        ..Default::default()
    })
}

/// copy_sheet is a sheet.duplicate of from as name.
fn copy_sheet(from: &str, name: &str) -> LawOp {
    law_op(SheetDuplicate {
        at: at_sheet(&format!("sheet:{from}")),
        name: name.into(),
        ..Default::default()
    })
}

/// named_sheets are empty sheets with names.
fn named_sheets(names: &[&str]) -> Vec<Sheet> {
    let sheet = |n: &&str| Sheet {
        name: n.to_string(),
        ..Default::default()
    };
    names.iter().map(sheet).collect()
}

/// A sheet added to a Strict workbook, new or a copy, has the relationship
/// type of the workbook's own sheets.
#[test]
fn strict_sheet_relationship() {
    let strict = ctypes::rebase(&format!("{NS_REL_STRICT}/x"), ctypes::REL_WORKSHEET).unwrap();
    let book = Book {
        sheets: named_sheets(&["A"]),
        ..Default::default()
    };
    let change = |_: &str, body: String| {
        body.replace(NS_MAIN, NS_STRICT)
            .replace(NS_REL, NS_REL_STRICT)
    };
    let out = entries_run(&book, change, &[add_sheet("B"), copy_sheet("A", "C")]).unwrap();
    let rels = &out["xl/_rels/workbook.xml.rels"];
    assert_eq!(rels.matches(&format!("\"{strict}\"")).count(), 3, "{rels}");
    assert!(!rels.contains(ctypes::REL_WORKSHEET), "{rels}");
}
