//! The sheet.duplicate laws. laws::Suite models an operation that sets a
//! value of a target inside one part; a copy adds parts and changes the
//! workbook, its relationships and the content types, which the suite's
//! untargeted law (every other part byte for byte, the part count equal)
//! cannot express, and a copy has no identity write. So the five laws are
//! written here with the harness's helpers:
//!
//!   - identity: a copy and the delete of the copy (its alias) in one plan
//!     write nothing, on a workbook without formulas (with formulas the
//!     calculation chain goes, as sheet.delete documents);
//!   - read after write: the copy reads as its source (cells, merges,
//!     hyperlinks, validations, conditional formats, filter, hidden rows
//!     and columns), with the source's sheet-scoped names;
//!   - untargeted: every part but the workbook, its relationships, the
//!     content types and the calculation chain is byte for byte the
//!     input's, the source sheet's included; the added parts are the copy,
//!     its relationships, its printer settings and its tables; in the workbook only
//!     sheets, definedNames, bookViews and calcPr change;
//!   - atomicity: a plan failing after the copy, and a fault at each save
//!     stage, leave the file as it was;
//!   - sequencing: [copy a, copy b] equals [copy a] then [copy b].
use crate::laws_test::*;
use crate::testbook::{Book, Part, Sheet, parts};
use gostd::path;
use laws::{TempDir, private, snapshot};
use ooxml_ctypes as ctypes;
use std::collections::BTreeMap;
use std::rc::Rc;
use xlsx_ops::{
    BEFORE, CellSet, Position, SheetAdd, SheetDelete, SheetDuplicate, at_cell, at_sheet, num,
};

/// dup_law_book is the laws' workbook: a sheet with a filter, merges,
/// cols, a URL hyperlink and printer settings, sheet-scoped names, and a
/// second, selected sheet; no calculation chain.
fn dup_law_book() -> Book {
    let printer = "xl/printerSettings/printerSettings1.bin";
    Book {
        defined_names: concat!(
            r#"<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Budget!$A$1:$B$2</definedName>"#,
            r#"<definedName name="_xlnm.Print_Area" localSheetId="0">Budget!$A$1:$C$9</definedName>"#,
            r#"<definedName name="Mine" localSheetId="1">Other!$A$1</definedName>"#
        )
        .into(),
        active_tab: 1,
        sheets: vec![
            Sheet {
                name: "Budget".into(),
                head: r#"<cols><col min="1" max="1" width="20" customWidth="1"/></cols>"#.into(),
                rows: r#"<row r="1"><c r="A1"><v>1</v></c><c r="B1" t="inlineStr"><is><t>x</t></is></c></row><row r="2" hidden="1"><c r="A2"><v>2</v></c></row>"#.into(),
                tail: concat!(
                    r#"<autoFilter ref="A1:B2"/><mergeCells count="1"><mergeCell ref="C1:D1"/></mergeCells>"#,
                    r#"<conditionalFormatting sqref="A1:A2"><cfRule type="expression" priority="1"><formula>A1&gt;1</formula></cfRule></conditionalFormatting>"#,
                    r#"<dataValidations count="1"><dataValidation type="whole" sqref="A1:A2"><formula1>0</formula1><formula2>9</formula2></dataValidation></dataValidations>"#,
                    r#"<hyperlinks><hyperlink ref="A1" r:id="rIdL"/><hyperlink ref="B1" location="Other!A1"/></hyperlinks>"#
                )
                .into(),
                end: r#"<pageSetup orientation="landscape" r:id="rIdP"/>"#.into(),
                rels: vec![
                    format!(r#"<Relationship Id="rIdL" Type="{}" Target="https://example.com/" TargetMode="External"/>"#, ctypes::REL_HYPERLINK),
                    format!(r#"<Relationship Id="rIdP" Type="{}" Target="../printerSettings/printerSettings1.bin"/>"#, ctypes::REL_PRINTER_SETTINGS),
                ],
                ..Default::default()
            },
            Sheet {
                name: "Other".into(),
                views: r#"<sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>"#.into(),
                rows: r#"<row r="1"><c r="A1"><v>5</v></c></row>"#.into(),
                ..Default::default()
            },
        ],
        parts: vec![Part { name: printer.into(), content_type: ctypes::CT_SPREADSHEETML_PRINTER_SETTINGS.into(), body: "\x00printer\x01".into() }],
        ..Default::default()
    }
}

/// duplicate is the copy of sheet at as name, with the alias as_ when set.
fn duplicate(at: &str, name: &str, as_: &str) -> SheetDuplicate {
    SheetDuplicate {
        at: at_sheet(&xlsx_model::sheet_id(at)),
        name: name.into(),
        as_: text(as_),
        ..Default::default()
    }
}

/// delete is the sheet.delete of the sheet at.
fn delete(at: &str) -> LawOp {
    law_op(SheetDelete { at: at_sheet(at) })
}

/// sheet_look is what read shows of sheet name of data, with the sheet's
/// own prefix taken off the addresses of what it holds (merges, hidden
/// runs, the at of hyperlinks, validations, conditional formats, the
/// filter and notes, the cells a note's reason names, and a spill member's
/// anchor) so that a copy and its source compare. Formulas and hyperlink
/// locations keep every sheet name: a copy keeps them as they are.
fn sheet_look(data: &[u8], name: &str) -> String {
    let request = xlsx_read::CellsRequest {
        sheet: xlsx_model::sheet_id(name),
        ..Default::default()
    };
    let mut c = xlsx_read::cells(data, &request, &Default::default())
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let prefix = xlsx_formula::sheet_prefix(name, "");
    let local = |a: &mut String| *a = format!("SHEET!{}", a.strip_prefix(&prefix).unwrap_or(a));
    c.merges.iter_mut().chain(&mut c.hidden).for_each(local);
    c.hyperlinks.iter_mut().for_each(|h| local(&mut h.at));
    c.validations.iter_mut().for_each(|v| local(&mut v.at));
    c.conditional_formats
        .iter_mut()
        .for_each(|f| local(&mut f.at));
    c.auto_filter.iter_mut().for_each(|f| local(&mut f.at));
    for n in &mut c.notes {
        local(&mut n.at);
        n.reason = n.reason.replace(&format!(" {prefix}"), " SHEET!");
    }
    // A spill or array member names its anchor sheet-qualified.
    let quoted = show_json(&prefix);
    let spill = format!(r#""spill":{}"#, quoted.trim_end_matches('"'));
    [
        show_json(&*c.cells).replace(&spill, r#""spill":"SHEET!"#),
        show_json(&c.merges),
        show_json(&c.hyperlinks),
        show_json(&c.validations),
        show_json(&c.conditional_formats),
        show_json(&c.auto_filter),
        show_json(&c.hidden),
        show_json(&c.notes),
    ]
    .join("\n")
}

/// scoped_names returns the refers_to of the names scoped to sheet, by
/// name, with the sheet's prefix replaced as sheet_look does.
fn scoped_names(data: &[u8], sheet: &str) -> BTreeMap<String, String> {
    let (scope, prefix) = (
        xlsx_model::sheet_id(sheet),
        xlsx_formula::sheet_prefix(sheet, ""),
    );
    let names = xlsx_read::workbook(data, &Default::default())
        .unwrap()
        .names;
    names
        .into_iter()
        .filter(|n| n.scope == scope)
        .map(|n| (n.name, n.refers_to.replace(&prefix, "SHEET!")))
        .collect()
}

/// workbook_rest returns the name of the workbook part of the package data
/// and its root's content without the elements sheet.duplicate may change
/// (sheets, definedNames, bookViews, calcPr), each child's bytes in order.
fn workbook_rest(data: &[u8]) -> (String, Vec<u8>) {
    let pkg = opc::open_bytes(data, opc::default_limits()).unwrap();
    let name = xlsx_edit::new(&pkg).unwrap().workbook_part();
    let root = pkg
        .part(&name)
        .unwrap()
        .tree()
        .unwrap()
        .root()
        .expect("the workbook has a root");
    let kept = root
        .elements_seq()
        .filter(|e| !["sheets", "definedNames", "bookViews", "calcPr"].contains(&e.local()));
    (name, kept.flat_map(|e| e.raw()).collect())
}

/// check_parts checks that a copy's output (written, from input) keeps
/// every input part but the content types, the workbook, its relationships
/// and a calculation chain byte for byte, lists the parts it changed
/// (changed), adds only a worksheet beside the workbook part (worksheets/
/// in its folder), its relationships, printer settings and tables, and changes in
/// the workbook part only the elements workbook_rest leaves out.
fn check_parts(input: &[u8], written: &[u8], changed: &[String]) {
    let slashed = |data: &[u8]| -> BTreeMap<String, Vec<u8>> {
        parts(data)
            .unwrap()
            .into_iter()
            .map(|(name, b)| (format!("/{name}"), b))
            .collect()
    };
    let (a, b) = (slashed(input), slashed(written));
    let ((workbook, rest), (_, rest_after)) = (workbook_rest(input), workbook_rest(written));
    let changeable = [
        "/[Content_Types].xml".to_string(),
        workbook.clone(),
        opc::rels_name(&workbook),
    ];
    for (name, x) in &a {
        let y = b.get(name);
        if changeable.contains(name) || path::base(name).eq_ignore_ascii_case("calcChain.xml") {
            assert!(
                y.is_none() || y == Some(x) || changed.contains(name),
                "{name} changed but is not listed"
            );
        } else {
            assert!(y.is_some(), "{name} is gone");
            assert!(y == Some(x), "{name} changed");
        }
    }
    let worksheets = format!("{}/worksheets/", path::dir(&workbook));
    for name in b.keys().filter(|name| !a.contains_key(*name)) {
        assert!(changed.contains(name), "added {name} is not listed");
        assert!(
            name.starts_with(&worksheets)
                || name.contains("/printerSettings")
                || name.contains("/tables/"),
            "added {name}"
        );
    }
    assert!(
        rest == rest_after,
        "the workbook changed outside sheets, definedNames, bookViews and calcPr"
    );
}

/// The five laws on the law workbook, for a copy of each sheet.
#[test]
fn laws_sheet_duplicate() {
    check_laws(&dup_law_book(), &["Budget", "Other"], &[]);
}

/// The same laws for a sheet with tables, whose copies have new names: the
/// copy's formulas, validations, formats and names say those.
#[test]
fn laws_sheet_duplicate_tables() {
    check_laws(
        &dup_tables_book(),
        &["Data"],
        &[("Sales7", "Sales"), ("Tax_8", "Tax")],
    );
}

/// dup_tables_book has a sheet with two tables, one without a header row,
/// that every kind of formula reads, and a sheet that reads one of them.
fn dup_tables_book() -> Book {
    Book {
        defined_names: concat!(
            r#"<definedName name="Mine" localSheetId="0">SUM(Sales[Qty],Data!$A$1)</definedName>"#,
            r#"<definedName name="All">SUM(Sales[Qty])</definedName>"#
        )
        .into(),
        sheets: vec![
            Sheet {
                name: "Data".into(),
                rows: concat!(
                    r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="B1" t="inlineStr"><is><t>Qty</t></is></c><c r="D1"><v>3</v></c></row>"#,
                    r#"<row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>2</v></c><c r="D2"><v>4</v></c></row>"#
                )
                .into(),
                tail: concat!(
                    r#"<conditionalFormatting sqref="A1:A2"><cfRule type="expression" priority="1"><formula>A1&gt;ROWS(Sales)</formula></cfRule></conditionalFormatting>"#,
                    r#"<dataValidations count="1"><dataValidation type="whole" sqref="A1:A2"><formula1>0</formula1><formula2>ROWS(Tax)</formula2></dataValidation></dataValidations>"#
                )
                .into(),
                tables: vec![
                    r#"<table id="5" name="Sales" displayName="Sales" ref="A1:B2"><autoFilter ref="A1:B2"/><tableColumns count="2"><tableColumn id="1" name="Item"/><tableColumn id="2" name="Qty"><calculatedColumnFormula>Sales[[#This Row],[Item]]*ROWS(Tax)</calculatedColumnFormula></tableColumn></tableColumns><tableStyleInfo name="TableStyleLight1"/></table>"#.into(),
                    r#"<table id="2" name="Tax" displayName="Tax" ref="D1:D2" headerRowCount="0"><tableColumns count="1"><tableColumn id="1" name="Rate"/></tableColumns></table>"#.into(),
                ],
                ..Default::default()
            },
            Sheet {
                name: "Sum".into(),
                rows: r#"<row r="1"><c r="A1"><v>2</v></c></row>"#.into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// check_laws checks the laws for a copy of each of sheets of book; renames
/// are the names of the copied tables with those of their sources.
fn check_laws(book: &Book, sheets: &[&str], renames: &[(&str, &str)]) {
    let dir = TempDir::new();
    let src = book.write(&dir, "in.xlsx").unwrap();
    let back = |mut s: String| {
        for (copy, source) in renames {
            s = s.replace(copy, source);
        }
        s
    };
    for &sheet in sheets {
        // Identity: a copy deleted in the same plan writes nothing.
        let doc = private(&src);
        let before = snapshot(&doc.path);
        let res = law_run(
            &doc.path,
            &doc.path,
            &[law_op(duplicate(sheet, "Copy", "c")), delete("$c")],
        )
        .unwrap_or_else(|e| panic!("{sheet}: copy and delete: {e}"));
        assert!(
            res.saved.is_empty(),
            "{sheet}: copy and delete saved {}",
            res.saved
        );
        before
            .same(&doc.path)
            .unwrap_or_else(|e| panic!("{sheet}: copy and delete: {e}"));

        // Read after write and untargeted.
        let copy = law_op(duplicate(sheet, "Copy", ""));
        let out = dir.file("out.xlsx");
        let res = law_run(&src, &out, std::slice::from_ref(&copy))
            .unwrap_or_else(|e| panic!("{sheet}: {e}"));
        let (input, written) = (file_bytes(&src), file_bytes(&out));
        let source = sheet_look(&input, sheet);
        assert_eq!(
            back(sheet_look(&written, "Copy")),
            source,
            "{sheet}: the copy and the source"
        );
        assert_eq!(
            sheet_look(&written, sheet),
            source,
            "{sheet}: the source after and before"
        );
        let names = scoped_names(&input, sheet);
        assert!(!names.is_empty(), "{sheet} has no names of its own");
        assert_eq!(
            scoped_names(&written, "Copy")
                .into_iter()
                .map(|(name, refers_to)| (name, back(refers_to)))
                .collect::<BTreeMap<_, _>>(),
            names,
            "{sheet}: the names of the copy and of the source"
        );
        check_parts(&input, &written, &res.parts);

        // Atomicity: a failing op after the copy, and each save stage.
        let doc = private(&src);
        let before = snapshot(&doc.path);
        let failing = law_run(
            &doc.path,
            &doc.path,
            &[copy.clone(), delete("sheet:dd no such sheet")],
        );
        assert!(
            failing.is_err(),
            "{sheet}: a plan failing after the copy succeeded"
        );
        before
            .same(&doc.path)
            .unwrap_or_else(|e| panic!("{sheet}: failing plan: {e}"));
        for stage in [
            opc::STAGE_CREATE,
            opc::STAGE_WRITE,
            opc::STAGE_CHMOD,
            opc::STAGE_SYNC,
            opc::STAGE_CLOSE,
            opc::STAGE_RENAME,
        ] {
            let doc = private(&src);
            let before = snapshot(&doc.path);
            let fault = move |st: &str, _: &str| {
                if st == stage {
                    Err(gostd::errorf!("injected at {}", st))
                } else {
                    Ok(())
                }
            };
            let restore = opc::set_fault_hook_for(&doc.path, Rc::new(fault));
            let res = law_run(&doc.path, &doc.path, std::slice::from_ref(&copy));
            restore();
            assert!(
                res.is_err(),
                "{sheet}: commit succeeded with a fault at {stage}"
            );
            before
                .same(&doc.path)
                .unwrap_or_else(|e| panic!("{sheet}: fault at {stage}: {e}"));
        }
    }

    // Sequencing: the second copy is of the first, placed before its
    // source.
    let next = SheetDuplicate {
        to: Some(at_sheet(&xlsx_model::sheet_id(sheets[0]))),
        position: Some(Position(BEFORE.into())),
        ..duplicate("A", "B", "")
    };
    same_sequence(&src, &law_op(duplicate(sheets[0], "A", "")), &law_op(next));
}

/// The copied tables as read lists them and as the plan reports them, the
/// parts that hold them, and the source's untouched beside them.
#[test]
fn sheet_duplicate_copies_tables() {
    let dir = TempDir::new();
    let mut book = dup_tables_book();
    book.sheets[1].rows = r#"<row r="1"><c r="A1"><f>SUM(Sales[Qty])</f><v>2</v></c></row>"#.into();
    book.sheets[0].rows = book.sheets[0].rows.replace(
        r#"<c r="D2"><v>4</v></c>"#,
        r#"<c r="D2"><v>4</v></c><c r="F2"><f>SUM(Sales[Qty])+Data!A2</f><v>3</v></c>"#,
    );
    let uid = r#"<table xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision" xr:uid="{00000000-0000-0000-0000-00000000000A}""#;
    book.sheets[0].tables[0] = book.sheets[0].tables[0].replacen("<table", uid, 1);
    let src = book.write(&dir, "in.xlsx").unwrap();
    let out = dir.file("out.xlsx");
    let res = law_run(&src, &out, &[law_op(duplicate("Data", "Copy", ""))]).unwrap();
    let opt = Default::default();
    let tables = xlsx_read::tables(&file_bytes(&out), "", &opt)
        .unwrap()
        .tables;
    let shown: Vec<String> = tables.iter().map(show_json).collect();
    let want = [
        r#"{"id":"table:Sales","at":"Data!A1:B2","name":"Sales","header":true,"style":"TableStyleLight1","columns":["Item","Qty"]}"#,
        r#"{"id":"table:Tax","at":"Data!D1:D2","name":"Tax","header":false,"columns":["Rate"]}"#,
        r#"{"id":"table:Sales7","at":"Copy!A1:B2","name":"Sales7","header":true,"style":"TableStyleLight1","columns":["Item","Qty"]}"#,
        r#"{"id":"table:Tax_8","at":"Copy!D1:D2","name":"Tax_8","header":false,"columns":["Rate"]}"#,
    ];
    assert_eq!(shown, want);
    for table in &want[2..] {
        assert!(
            res.changed.iter().any(|c| c.as_str() == *table),
            "{:?}",
            res.changed
        );
    }
    let after = laws::parts(&out).unwrap();
    let text = |name: &str| String::from_utf8_lossy(&after[name]).into_owned();
    let table = text("/xl/tables/table3.xml");
    assert!(
        table.contains(r#"id="6" name="Sales7" displayName="Sales7""#),
        "{table}"
    );
    assert!(
        table.contains("<calculatedColumnFormula>Sales7[[#This Row],[Item]]*ROWS(Tax_8)<"),
        "{table}"
    );
    assert!(
        !table.contains("00000000000A"),
        "the copy has the table's own GUID"
    );
    assert!(text("/xl/tables/table4.xml").contains(r#"id="7""#));
    let copy = text("/xl/worksheets/sheet3.xml");
    assert!(copy.contains("<f>SUM(Sales7[Qty])+Data!A2</f>"), "{copy}");
    assert!(text("/xl/worksheets/sheet2.xml").contains("<f>SUM(Sales[Qty])</f>"));
}

/// A table linked to a query, one that is no table, and a formula that does
/// not lex are refused; a formula that names no table is copied as it is.
#[test]
fn sheet_duplicate_table_refusals() {
    let code = |change: &dyn Fn(&mut Sheet)| {
        let mut book = dup_tables_book();
        change(&mut book.sheets[0]);
        let copy = law_op(duplicate("Data", "Copy", ""));
        book_run(&book, &[copy]).map(drop).map_err(|e| {
            let e = refusal(&e).unwrap_or_else(|| panic!("{e}"));
            assert_eq!(e.path, "ops[0].at");
            e.code.to_string()
        })
    };
    let failed = |c: &str| Err(c.to_string());
    let table = |from: &'static str, to: &'static str| {
        move |s: &mut Sheet| s.tables[0] = s.tables[0].replace(from, to)
    };
    let cell = |f: &'static str| {
        move |s: &mut Sheet| {
            s.rows = s.rows.replace(
                r#"<c r="D2"><v>4</v></c>"#,
                &format!(r#"<c r="D2"><v>4</v></c><c r="F2"><f>{f}</f></c>"#),
            )
        }
    };
    assert_eq!(code(&|_| ()), Ok(()));
    let query = table(r#" id="5""#, r#" id="5" tableType="queryTable""#);
    assert_eq!(code(&query), failed(cli::CODE_OPERATION_FAILED));
    let unreadable = failed(cli::CODE_UNREADABLE_TARGET);
    assert_eq!(
        code(&table(r#"ref="A1:B2"><auto"#, r#"ref="?"><auto"#)),
        unreadable
    );
    assert_eq!(code(&cell("Sales[Qty]+(")), unreadable);
}

/// A copy of formulas drops the calculation chain, and asks for a
/// recalculation only when a value may change: a copy without formulas asks
/// for none, one placed inside a formula's sheet span does.
#[test]
fn sheet_duplicate_recalc() {
    let dir = TempDir::new();
    let run = |book: &Book, ops: &[LawOp]| {
        let r = law_run(
            &book.write(&dir, "in.xlsx").unwrap(),
            &dir.file("out.xlsx"),
            ops,
        )
        .unwrap();
        let stale = r.hazards.iter().any(|h| h.kind == "stale_values");
        (r.parts.iter().any(|p| p == "/xl/calcChain.xml"), stale)
    };
    let copy = |at: &str| law_op(duplicate(at, "Copy", ""));
    assert_eq!(
        run(&v2_book(), &[copy("Budget")]),
        (true, false),
        "a copy with formulas"
    );

    let set = law_op(CellSet {
        at: at_cell("Copy!A1"),
        value: num(1.0),
    });
    assert!(
        run(&v2_book(), &[copy("Other"), set]).0,
        "a copy whose formula is overwritten kept the chain"
    );

    let mut plain = v2_book();
    plain.sheets[1].rows = r#"<row r="1"><c r="B1"><v>5</v></c></row>"#.into();
    assert_eq!(
        run(&plain, &[copy("Other")]),
        (false, false),
        "a copy without formulas"
    );

    let mut span = v2_book();
    let rows = r#"<row r="1"><c r="A1"><f>SUM(Budget:Other!B1)</f><v>5</v></c></row>"#;
    span.sheets.push(Sheet {
        name: "Sum".into(),
        rows: rows.into(),
        ..Default::default()
    });
    assert!(
        run(&span, &[copy("Budget")]).1,
        "a copy inside Budget:Other asks for no recalculation"
    );
    let add = |to: &str, position: &str| {
        law_op(SheetAdd {
            name: "New".into(),
            to: Some(at_sheet(to)),
            position: Some(Position(position.into())),
            ..SheetAdd::default()
        })
    };
    for (op, stale) in [
        (add("sheet:Budget", "after"), true),
        (add("sheet:Other", "after"), false),
        (add("sheet:Budget", "before"), false),
    ] {
        assert_eq!(run(&span, &[op]).1, stale, "a sheet added beside the span");
    }
}

/// Relationships that target one printer settings part target its one copy
/// in the copied sheet.
#[test]
fn sheet_duplicate_shared_settings() {
    let dir = TempDir::new();
    let mut book = dup_law_book();
    for (id, target) in [
        ("a", "../printerSettings/printerSettings1.bin"),
        ("b", "/xl/PrinterSettings/printerSettings1.bin"),
        ("c", "../printerSettings/none.bin"),
    ] {
        book.sheets[0].rels.push(format!(
            r#"<Relationship Id="{id}" Type="{}" Target="{target}"/>"#,
            ctypes::REL_PRINTER_SETTINGS
        ));
    }
    let out = dir.file("out.xlsx");
    law_run(
        &book.write(&dir, "in.xlsx").unwrap(),
        &out,
        &[law_op(duplicate("Budget", "Copy", ""))],
    )
    .unwrap();
    let parts = parts(&file_bytes(&out)).unwrap();
    let rels = String::from_utf8_lossy(&parts["xl/worksheets/_rels/sheet3.xml.rels"]).into_owned();
    let copies = rels.matches(r#"Target="../printerSettings/printerSettings2.bin""#);
    assert_eq!(copies.count(), 3, "{rels}");
    assert!(rels.contains("none.bin"), "{rels}");
    assert!(!parts.contains_key("xl/printerSettings/printerSettings3.bin"));
}
