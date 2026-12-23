//! What plans write to the workbook's entries: names, sheets and their
//! relationships.
use crate::laws_test::*;
use crate::testbook::{Book, Part, Sheet, parts};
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

/// as_is leaves a part as the book writes it.
fn as_is(_: &str, body: String) -> String {
    body
}

/// refused_at checks that r is an operation_failed at path.
fn refused_at(r: gostd::Result<BTreeMap<String, String>>, path: &str) {
    refused_as(r, cli::CODE_OPERATION_FAILED, path);
}

/// refused_as checks that r is a refusal of code at path.
fn refused_as(r: gostd::Result<BTreeMap<String, String>>, code: &str, path: &str) {
    let e = refusal(&r.expect_err(path)).expect("a contract error");
    let want = (code.to_string(), path.to_string());
    assert_eq!((e.code.to_string(), e.path.clone()), want);
}

/// add_name is a name.add of name for refers_to, on a sheet or ("") the
/// workbook.
fn add_name(name: &str, sheet: &str) -> LawOp {
    law_op(NameAdd {
        name: name.into(),
        refers_to: "=1".into(),
        scope: (!sheet.is_empty()).then(|| NameScope {
            sheet: sheet.into(),
            ..Default::default()
        }),
    })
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

/// A defined name is not a table's name, in the input or made by the plan,
/// in any scope and case.
#[test]
fn name_add_table_name() {
    let mut book = Book {
        sheets: named_sheets(&["Data", "Other"]),
        ..Default::default()
    };
    book.sheets[0].rows = r#"<row r="1"><c r="A1" t="inlineStr"><is><t>H</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>"#.into();
    book.sheets[0].tables = vec![r#"<table id="1" name="Sales" displayName="Sales" ref="A1:A2"><autoFilter ref="A1:A2"/><tableColumns count="1"><tableColumn id="1" name="H"/></tableColumns></table>"#.into()];
    for op in [add_name("SALES", ""), add_name("sales", "Other")] {
        refused_at(entries_run(&book, as_is, &[op]), "ops[0].name");
    }
    let drop = law_op(TableDelete {
        at: at_table("table:Sales"),
    });
    let ops = [add_name("Free", ""), drop, add_name("Sales", "")];
    entries_run(&book, as_is, &ops).unwrap();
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

/// A hidden chartsheet is not left selected.
#[test]
fn hide_chartsheet() {
    let views = r#"<sheetViews><sheetView tabSelected="1" zoomScale="90" workbookViewId="0"/></sheetViews>"#;
    let book = Book {
        sheets: named_sheets(&["A"]),
        parts: vec![Part {
            name: "xl/chartsheets/sheet1.xml".into(),
            content_type: ctypes::CT_SPREADSHEETML_CHARTSHEET.into(),
            body: format!(r#"<chartsheet xmlns="{NS_MAIN}"><sheetPr/>{views}</chartsheet>"#),
        }],
        rels: vec![format!(
            r#"<Relationship Id="rIdC" Type="{}" Target="chartsheets/sheet1.xml"/>"#,
            ctypes::REL_CHARTSHEET
        )],
        ..Default::default()
    };
    let change = |name: &str, body: String| {
        let entry =
            format!(r#"<sheet xmlns:r="{NS_REL}" name="Ch" sheetId="9" r:id="rIdC"/></sheets>"#);
        if name == "xl/workbook.xml" {
            body.replacen("</sheets>", &entry, 1)
        } else {
            body
        }
    };
    let hide = law_op(SheetSet {
        at: at_sheet("sheet:Ch"),
        state: Some("hidden".into()),
        ..Default::default()
    });
    let out = entries_run(&book, change, &[hide]).unwrap();
    let got = &out["xl/chartsheets/sheet1.xml"];
    let want = views.replace(r#" tabSelected="1""#, "");
    assert!(got.contains(&want), "{got}");
}

/// A sheet with one name twice, ignoring case, is not copied.
#[test]
fn duplicate_scoped_names_once() {
    let book = Book {
        defined_names: concat!(
            r#"<definedName name="Rate" localSheetId="0">1</definedName>"#,
            r#"<definedName name="RATE" localSheetId="0">2</definedName>"#,
            r#"<definedName name="rate">3</definedName>"#
        )
        .into(),
        sheets: named_sheets(&["A", "B"]),
        ..Default::default()
    };
    refused_as(
        entries_run(&book, as_is, &[copy_sheet("A", "C")]),
        cli::CODE_UNREADABLE_TARGET,
        "ops[0].at",
    );
}

/// A name deleted on one sheet and made on the sheet that takes its place
/// is a new name; made on the same sheet, it is the input's.
#[test]
fn name_scope_follows_sheet() {
    let kept = r#"<definedName name="N" comment="kept" localSheetId="0">1</definedName>"#;
    let book = Book {
        defined_names: kept.into(),
        sheets: named_sheets(&["A", "B"]),
        ..Default::default()
    };
    let drop = || {
        law_op(NameDelete {
            at: at_name("name:A!N"),
        })
    };
    let last = || {
        law_op(SheetReorder {
            at: at_sheet("sheet:A"),
            to: at_sheet("sheet:B"),
            position: Position(AFTER.into()),
        })
    };
    for (scope, place) in [("B", 0), ("A", 1)] {
        let out = entries_run(&book, as_is, &[drop(), last(), add_name("N", scope)]).unwrap();
        let want = format!(r#"<definedName name="N" localSheetId="{place}">1</definedName>"#);
        let got = &out["xl/workbook.xml"];
        assert!(got.contains(&want), "{scope}: {got}");
    }
    // The new sheet's id is the deleted one's.
    let one = Book {
        defined_names: kept.replace(r#"Id="0""#, r#"Id="1""#),
        ..book.clone()
    };
    for (name, want) in [
        ("C", r#"<definedName name="N" localSheetId="1">1<"#),
        (
            "b",
            r#"<definedName name="N" comment="kept" localSheetId="1">1<"#,
        ),
    ] {
        let delete = law_op(SheetDelete {
            at: at_sheet("sheet:B"),
        });
        let ops = [delete, add_sheet(name), add_name("N", name)];
        let out = entries_run(&one, as_is, &ops).unwrap();
        let got = &out["xl/workbook.xml"];
        assert!(got.contains(want), "{name}: {got}");
    }
    let out = entries_run(&book, as_is, &[drop(), add_name("N", "A"), add_sheet("C")]).unwrap();
    assert!(out["xl/workbook.xml"].contains(kept));
}
