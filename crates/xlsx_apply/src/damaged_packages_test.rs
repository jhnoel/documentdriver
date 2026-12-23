//! Edits and reads of packages whose zip, relationships or content types
//! are damaged: which code each gives, and where.
use crate::laws_test::{LawOp, law_op, law_run, refusal};
use crate::testbook::{Book, Part, Sheet, parts};
use laws::TempDir;
use std::collections::BTreeMap;
use std::rc::Rc;
use xlsx_ops::*;

const BROKEN: &[u8] = b"<Relationships><Rel";

/// book has the sheets S and T, and a chart on no sheet that reads S.
fn book() -> Vec<u8> {
    let sheet = |name: &str| Sheet {
        name: name.into(),
        rows: r#"<row r="1"><c r="A1"><v>1</v></c></row>"#.into(),
        ..Default::default()
    };
    let chart = Part {
        name: "xl/charts/chart1.xml".into(),
        content_type: ooxml_ctypes::CT_DRAWINGML_CHART.into(),
        body: "<chart/>".into(),
    };
    let book = Book {
        sheets: vec![sheet("S"), sheet("T")],
        parts: vec![chart],
        ..Default::default()
    };
    book.bytes().unwrap()
}

/// with is the package with the part name set to body, or left out.
fn with(name: &str, body: Option<&[u8]>) -> Vec<u8> {
    let mut members: BTreeMap<String, Vec<u8>> = parts(&book()).unwrap();
    members.remove(name);
    if let Some(body) = body {
        members.insert(name.into(), body.into());
    }
    opc::build_zip_of(members.iter().map(|(n, b)| (n.as_str(), b.as_slice()))).unwrap()
}

/// code applies op to data and returns the refusal's code and path, or "" and
/// "" when it saves.
fn code(data: &[u8], op: LawOp) -> (String, String) {
    let dir = TempDir::new();
    let (src, dst) = (dir.file("in.xlsx"), dir.file("out.xlsx"));
    std::fs::write(&src, data).unwrap();
    let Err(err) = law_run(&src, &dst, &[op]) else {
        return Default::default();
    };
    assert!(!std::path::Path::new(&dst).exists());
    let e = refusal(&err).unwrap_or_else(|| panic!("no contract error: {err}"));
    (e.code.to_string(), e.path)
}

fn set() -> LawOp {
    law_op(CellSet {
        at: at_cell("S!A1"),
        value: num(2.0),
    })
}

fn add() -> LawOp {
    law_op(SheetAdd {
        name: "New".into(),
        ..Default::default()
    })
}

fn duplicate() -> LawOp {
    law_op(SheetDuplicate {
        at: at_sheet("sheet:S"),
        name: "Copy".into(),
        ..Default::default()
    })
}

fn delete() -> LawOp {
    law_op(SheetDelete {
        at: at_sheet("sheet:S"),
    })
}

/// is makes a wanted code and path.
fn is(code: &str, path: &str) -> (String, String) {
    (code.into(), path.into())
}

/// A package that cannot be opened, or whose own relationships do not lead to
/// a workbook, is invalid_document for a read and for every operation.
#[test]
fn no_way_to_the_workbook() {
    let whole = book();
    for data in [
        whole[..whole.len() / 2].to_vec(),
        b"hello".to_vec(),
        Vec::new(),
        with("_rels/.rels", Some(BROKEN)),
        with("_rels/.rels", None),
    ] {
        for op in [set(), add(), delete()] {
            assert_eq!(code(&data, op), is(cli::CODE_INVALID_DOCUMENT, ""));
        }
        let err = match xlsx_read::workbook(&Rc::new(data.clone()), &Default::default()) {
            Err(err) => err,
            Ok(_) => panic!("read opens the package"),
        };
        let e = refusal(&err).expect("a contract error");
        assert_eq!(e.code, cli::CODE_INVALID_DOCUMENT);
    }
}

/// Content types that cannot be read stop only an operation that registers a
/// part; an edit of a cell saves, and copies them through.
#[test]
fn unreadable_content_types() {
    for body in [Some(&b"<Types><Def"[..]), None] {
        let data = with("[Content_Types].xml", body);
        assert_eq!(code(&data, set()), is("", ""));
        assert_eq!(
            code(&data, add()),
            is(cli::CODE_UNREADABLE_TARGET, "ops[0]")
        );
        let copy = code(&data, duplicate());
        assert_eq!(copy, is(cli::CODE_UNREADABLE_TARGET, "ops[0].at"));
        assert!(xlsx_read::workbook(&Rc::new(data.clone()), &Default::default()).is_ok());
    }
}

/// A sheet's own relationships that cannot be read stop the operations on
/// that sheet that need them, and no other.
#[test]
fn unreadable_part_relationships() {
    let rels = |sheet: u8| {
        with(
            &format!("xl/worksheets/_rels/sheet{sheet}.xml.rels"),
            Some(BROKEN),
        )
    };
    let unreadable = is(cli::CODE_UNREADABLE_TARGET, "ops[0].at");
    for op in [set(), duplicate(), delete()] {
        assert_eq!(code(&rels(1), op), unreadable);
    }
    assert_eq!(code(&rels(2), set()), is("", ""));
    assert_eq!(code(&rels(1), add()), is("", ""));
}

/// A part whose zip member is damaged stops an operation that reads it:
/// unreadable_target there.
#[test]
fn damaged_member() {
    let mut members = parts(&book()).unwrap();
    members.insert(
        "xl/worksheets/_rels/sheet2.xml.rels".into(),
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{}" Target="../charts/chart1.xml"/></Relationships>"#,
            ooxml_ctypes::REL_CHART
        )
        .into_bytes(),
    );
    let mut data =
        opc::build_zip_of(members.iter().map(|(n, b)| (n.as_str(), b.as_slice()))).unwrap();
    // The member's bytes follow its local header (30 bytes, the last two the
    // length of the extra field), its name and the extra field.
    let name = b"xl/charts/chart1.xml";
    let local = |w: &[u8]| w.starts_with(b"PK\x03\x04") && w.ends_with(name);
    let size = 30 + name.len();
    let at = data.windows(size).position(local).unwrap();
    let extra = usize::from(data[at + 28]);
    data[at + size + extra + 3] ^= 0xff;
    assert_eq!(
        code(&data, delete()),
        is(cli::CODE_UNREADABLE_TARGET, "ops[0]")
    );
}

/// A new part does not take the name of one that is gone but whose
/// relationships are left: they would become its own.
#[test]
fn relationships_left_behind() {
    let data = with("xl/worksheets/_rels/sheet3.xml.rels", Some(BROKEN));
    let dir = TempDir::new();
    for op in [add(), duplicate()] {
        let (src, dst) = (dir.file("in.xlsx"), dir.file("out.xlsx"));
        std::fs::write(&src, &data).unwrap();
        law_run(&src, &dst, &[op]).unwrap();
        let out = parts(&std::fs::read(&dst).unwrap()).unwrap();
        assert!(!out.contains_key("xl/worksheets/sheet3.xml"));
        assert!(out.contains_key("xl/worksheets/sheet4.xml"));
    }
}
