//! The table laws. A table is added and deleted as a part of its own with
//! the sheet's relationship, the content types' override and the sheet's
//! tableParts, so the format-neutral harness (laws::Suite), whose inverse
//! and untargeted laws allow one changed part, does not model it;
//! check_tables runs the same five laws with the table's own untargeted
//! rule (untouched):
//!
//!   - identity: every table read shows, sent back as table.add, in one
//!     plan, writes nothing (bytes and mtime);
//!   - inverse: a table deleted reads back absent and, added back with its
//!     name, range, header row and style, reads back as it was; a table
//!     added at a free slot reads back with its name and range;
//!   - untargeted: each of those writes changes only what untouched allows;
//!   - atomicity: a plan failing at each op, and at each save stage, leaves
//!     the file as it was; a fault after the rename is not reported;
//!   - sequencing: an add and the delete of it write nothing, and [a, b]
//!     equals [a] then [b], part for part.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet, parts};
use crate::*;
use gostd::strings::equal_fold;
use gostd::{Error, Result};
use laws::{TempDir, private, same_parts, snapshot};
use ooxml_xmlscan::{Token, element_end, find_attr, next};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use xlsx_ops::{TableAdd, TableDelete, at_range, at_table};
use xlsx_read::TableEntry;

/// tb_book is the table workbook:
///
///   - Data: a header row A1:D1 (a shared string, an inline string, a
///     shared string with a line break, a shared string) over three data
///     rows; no relationships part.
///   - Other: the table T1 on A1:B3 (header a, b), a formula reading it in
///     D1, merged cells F1:G2, an array formula on I1:I2, and a
///     conditional format reading T1 on K1.
///   - Filt: a sheet filter on A1:C5.
///   - Bad: header rows to refuse: B1 empty, C1 a number, D1 a formula, E1
///     "region" (Data's A1 differs only in case: fine, another table), F1
///     "Region" twice with G1.
///
/// The defined names: Rate (a constant) and UsesT3 (reads T3 on Third).
fn tb_book() -> Book {
    let sheet = |name: &str, dimension: &str, rows: &str| Sheet {
        name: name.into(),
        dimension: dimension.into(),
        rows: rows.into(),
        ..Default::default()
    };
    Book {
        sst: Some(strings(&["<t>Region</t>", "<t>Line\nTwo</t>", "<t>Total</t>", "<t>a</t>", "<t>b</t>", "<t>x</t>"])),
        defined_names: r#"<definedName name="Rate">0.2</definedName><definedName name="UsesT3">SUM(T3[x])</definedName>"#.into(),
        sheets: vec![
            sheet(
                "Data",
                "A1:D4",
                concat!(
                    r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="inlineStr"><is><t>Q1</t></is></c><c r="C1" t="s"><v>1</v></c><c r="D1" t="s"><v>2</v></c></row>"#,
                    r#"<row r="2"><c r="A2" t="inlineStr"><is><t>East</t></is></c><c r="B2"><v>1</v></c><c r="D2"><v>3</v></c></row>"#,
                    r#"<row r="3"><c r="A3" t="inlineStr"><is><t>West</t></is></c><c r="B3"><v>2</v></c></row>"#,
                    r#"<row r="4"><c r="A4" t="inlineStr"><is><t>North</t></is></c><c r="B4"><v>4</v></c></row>"#
                ),
            ),
            Sheet {
                tail: r#"<mergeCells count="1"><mergeCell ref="F1:G2"/></mergeCells><conditionalFormatting sqref="K1"><cfRule type="expression" priority="1"><formula>COUNT(T1[a])&gt;1</formula></cfRule></conditionalFormatting>"#.into(),
                tables: strings(&[r#"<table id="1" name="T1" displayName="T1" ref="A1:B3" totalsRowShown="0"><autoFilter ref="A1:B3"/><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns><tableStyleInfo name="TableStyleLight9" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>"#]),
                ..sheet(
                    "Other",
                    "A1:K3",
                    concat!(
                        r#"<row r="1"><c r="A1" t="s"><v>3</v></c><c r="B1" t="s"><v>4</v></c><c r="D1"><f>SUM(T1[b])</f><v>3</v></c><c r="I1"><f t="array" ref="I1:I2">A2:A3</f><v>1</v></c></row>"#,
                        r#"<row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>1</v></c><c r="I2"><v>2</v></c></row><row r="3"><c r="A3"><v>2</v></c><c r="B3"><v>2</v></c></row>"#
                    ),
                )
            },
            Sheet {
                tail: r#"<autoFilter ref="A1:C5"/>"#.into(),
                ..sheet("Filt", "A1:C5", r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>2</v></c><c r="C1" t="s"><v>5</v></c></row>"#)
            },
            sheet(
                "Bad",
                "A1:G2",
                r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="inlineStr"><is><t></t></is></c><c r="C1"><v>7</v></c><c r="D1" t="str"><f>"q"</f><v>q</v></c><c r="E1" t="inlineStr"><is><t>region</t></is></c><c r="F1" t="s"><v>0</v></c><c r="G1" t="s"><v>0</v></c></row>"#,
            ),
            Sheet {
                tables: strings(&[r#"<table id="7" name="T3" displayName="T3" ref="A1:A2" totalsRowShown="0"><autoFilter ref="A1:A2"/><tableColumns count="1"><tableColumn id="1" name="x"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>"#]),
                ..sheet("Third", "A1:A2", r#"<row r="1"><c r="A1" t="s"><v>5</v></c></row><row r="2"><c r="A2"><v>1</v></c></row>"#)
            },
        ],
        ..Default::default()
    }
}

/// LawTable is one table of a workbook as the laws need it.
#[derive(Debug)]
struct LawTable {
    entry: TableEntry,
    header: bool,
    style: Option<String>,
    sheet_part: String,
    table_part: String,
}

impl LawTable {
    /// is reports whether the table's name is name, ignoring case.
    fn is(&self, name: &str) -> bool {
        equal_fold(&self.entry.name, name)
    }

    /// send_back is the table.add that writes the table as read shows it.
    fn send_back(&self) -> TableAdd {
        TableAdd {
            at: at_range(&self.entry.ref_),
            name: self.entry.name.clone(),
            header: Some(self.header),
            style: None,
        }
    }

    /// same reports whether the table shows as other: read's entry, its
    /// header setting and, with style, its style.
    fn same(&self, other: &LawTable, style: bool) -> bool {
        self.entry == other.entry
            && self.header == other.header
            && (!style || self.style == other.style)
    }
}

/// delete is the table.delete of the table name.
fn delete(name: &str) -> LawOp {
    law_op(TableDelete {
        at: at_table(&xlsx_model::table_id(name)),
    })
}

/// law_tables returns the tables of the workbook at path, in read's order.
fn law_tables(path: &str) -> Result<Vec<LawTable>> {
    let w = open_edit(path)?;
    let mut refs = Vec::new();
    for r in w.sheets() {
        if r.kind == xlsx_edit::SheetKind::KindWorksheet && !r.part.is_empty() {
            refs.extend(
                w.tables(&r.name)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|t| (r.part.clone(), t)),
            );
        }
    }
    let mut out = Vec::new();
    for entry in xlsx_read::workbook(&file_bytes(path), &Default::default())?.tables {
        let Some((sheet_part, t)) = refs.iter().find(|(_, t)| equal_fold(&t.name, &entry.name))
        else {
            continue;
        };
        let root = w.small_tree(&t.part).ok().and_then(|doc| doc.root());
        let info = root.and_then(|root| root.child(root.space(), "tableStyleInfo"));
        let style = info.and_then(|n| n.attr("name")).map(|s| s.to_string());
        out.push(LawTable {
            entry,
            header: t.header_rows == 1,
            style,
            sheet_part: sheet_part.clone(),
            table_part: t.part.clone(),
        });
    }
    Ok(out)
}

/// Exercised counts what check_tables exercised.
#[derive(Debug, Default)]
struct Exercised {
    targets: usize,
    identity: usize,
    deleted_back: usize,
    delete_refused: usize,
    added: usize,
    add_refused: usize,
    pairs: usize,
    sequence: usize,
    atomic: usize,
    /// style_gap counts tables added back without their style, which only
    /// the deleted table named.
    style_gap: usize,
    /// renamed counts tables without a header row added back with
    /// generated column names other than theirs.
    renamed: usize,
}

/// is_refusal reports whether err is a documented refusal of a table op.
fn is_refusal(err: &Error) -> bool {
    refusal(err).is_some_and(|e| {
        e.code == cli::CODE_OPERATION_FAILED || e.code == cli::CODE_UNREADABLE_TARGET
    })
}

/// Slot is a free place for a new table: its range and whether its first
/// row is a header row.
type Slot = (&'static str, bool);

/// check_tables runs the table laws on the workbook at src: its tables (up
/// to budget of them deleted and added back) and the slots, each added as
/// a table named Law1, Law2, ...
fn check_tables(src: &str, slots: &[Slot], budget: usize, rep: &mut Exercised) {
    let doc = private(src);
    let path = &*doc.path;
    let tables = law_tables(path).unwrap();
    rep.targets += tables.len();
    if !tables.is_empty() {
        let before = snapshot(path);
        let back: Vec<LawOp> = tables.iter().map(|t| law_op(t.send_back())).collect();
        law_run(path, path, &back).unwrap_or_else(|e| panic!("identity plan: {e}"));
        before
            .same(path)
            .unwrap_or_else(|e| panic!("identity plan: {e}"));
        rep.identity += 1;
    }
    for t in tables.iter().take(budget) {
        delete_and_add_back(path, t, rep);
    }
    // The inverse law at the slots, the add and delete pairs, and what the
    // atomicity and sequencing laws apply.
    let mut accepted = Vec::new();
    for (k, slot) in (1..).zip(slots) {
        accepted.extend(add_at(path, &format!("Law{k}"), *slot, rep));
    }
    for pair in accepted.chunks_exact(2) {
        let dir = TempDir::new();
        let (one, two) = (dir.file("one.xlsx"), dir.file("two.xlsx"));
        let (both, first) = (law_run(path, &one, pair), law_run(path, &two, &pair[..1]));
        if both.is_err() || first.is_err() {
            let refused = |r: &Result<ApplyResult>| r.as_ref().is_err_and(is_refusal);
            assert!(
                refused(&both) && refused(&first),
                "sequencing: {:?} / {:?}",
                both.err(),
                first.err()
            );
            continue;
        }
        law_run(&two, &two, &pair[1..]).unwrap_or_else(|e| panic!("sequencing [b]: {e}"));
        same_parts(&one, &two, "")
            .unwrap_or_else(|e| panic!("sequencing: [a, b] and [a] then [b]: {e}"));
        rep.sequence += 1;
    }
    if let Some(add) = accepted.first() {
        atomicity(src, add, rep);
    }
}

/// delete_and_add_back is the inverse law of the table t of the workbook
/// at path.
fn delete_and_add_back(path: &str, t: &LawTable, rep: &mut Exercised) {
    let name = &t.entry.name;
    let dir = TempDir::new();
    let (del, back) = (dir.file("del.xlsx"), dir.file("back.xlsx"));
    let res = match law_run(path, &del, &[delete(name)]) {
        Ok(res) => res,
        Err(e) => {
            assert!(is_refusal(&e), "{name}: delete: {e}");
            rep.delete_refused += 1;
            return;
        }
    };
    assert!(
        !law_tables(&del).unwrap().iter().any(|o| o.is(name)),
        "{name}: a deleted table reads back"
    );
    untouched(path, &del, &t.sheet_part, &t.table_part, &res.parts);
    let mut add = TableAdd {
        style: t.style.clone(),
        ..t.send_back()
    };
    let mut res = law_run(&del, &back, &[law_op(add.clone())]);
    if res
        .as_ref()
        .is_err_and(|e| refusal(e).is_some_and(|e| e.path == "ops[0].style"))
    {
        // The style was named only by the deleted table: the tool holds no
        // list of the built-in styles (an open gap), so the table comes
        // back with the workbook's default style.
        add.style = None;
        res = law_run(&del, &back, &[law_op(add.clone())]);
        rep.style_gap += 1;
    }
    let res = res.unwrap_or_else(|e| panic!("{name}: add back: {e}"));
    let mut got = law_tables(&back).unwrap();
    let i = got
        .iter()
        .position(|o| o.is(name))
        .unwrap_or_else(|| panic!("{name}: added back is gone: {got:?}"));
    let got = &mut got[i];
    if !t.header && got.entry.columns != t.entry.columns {
        // A table without a header row comes back with its columns named
        // Column1..n (table.add takes no column names): Excel in another
        // language names them so too (Spalte1, ...).
        got.entry.columns = t.entry.columns.clone();
        rep.renamed += 1;
    }
    assert!(
        got.same(t, add.style.is_some()),
        "{name}: added back reads {got:?}, was {t:?}"
    );
    untouched(&del, &back, &t.sheet_part, &got.table_part, &res.parts);
    rep.deleted_back += 1;
}

/// add_at adds a table named name at a slot of the workbook at path, alone
/// and with its delete, and returns the operation unless it was refused.
fn add_at(path: &str, name: &str, (at, header): Slot, rep: &mut Exercised) -> Option<LawOp> {
    let add = law_op(TableAdd {
        at: at_range(at),
        name: name.into(),
        header: Some(header),
        style: None,
    });
    let dir = TempDir::new();
    let out = dir.file("add.xlsx");
    let res = match law_run(path, &out, std::slice::from_ref(&add)) {
        Ok(res) => res,
        Err(e) => {
            assert!(is_refusal(&e), "{name} at {at}: {e}");
            rep.add_refused += 1;
            return None;
        }
    };
    let got = law_tables(&out).unwrap();
    let t = got
        .iter()
        .find(|t| t.entry.name == name && equal_fold(&t.entry.ref_, at) && t.header == header);
    let t = t.unwrap_or_else(|| panic!("{name} at {at} reads back {got:?}"));
    let shown: Vec<&str> = res.changed.iter().map(|c| c.as_str()).collect();
    let want = format!(r#""ref":{}"#, gostd::strconv::quote(&t.entry.ref_));
    assert!(
        shown.len() == 1 && shown[0].contains(&want),
        "{name}: changed {shown:?}"
    );
    untouched(path, &out, &t.sheet_part, &t.table_part, &res.parts);
    rep.added += 1;
    let before = snapshot(path);
    law_run(path, path, &[add.clone(), delete(name)])
        .unwrap_or_else(|e| panic!("{name}: add then delete: {e}"));
    before
        .same(path)
        .unwrap_or_else(|e| panic!("{name}: add then delete: {e}"));
    rep.pairs += 1;
    Some(add)
}

/// faulted applies add in place at path with a fault at the nth time the
/// save reaches stage (0: every time); it returns the result and how often
/// the stage was reached.
fn faulted(
    path: &str,
    add: &LawOp,
    stage: &'static str,
    nth: usize,
) -> (Result<ApplyResult>, usize) {
    let seen = Rc::new(Cell::new(0));
    let count = seen.clone();
    let hook = move |st: &str, _: &str| {
        if st == stage {
            count.set(count.get() + 1);
            if nth == 0 || count.get() == nth {
                return Err(gostd::errorf!("injected at {}", st));
            }
        }
        Ok(())
    };
    let restore = opc::set_fault_hook_for(path, Rc::new(hook));
    let res = law_run(path, path, std::slice::from_ref(add));
    restore();
    (res, seen.get())
}

/// atomicity fails a plan of add at each op and at each save stage on
/// private copies of src: the file stays as it was; a fault after the
/// rename is not reported and the file is written.
fn atomicity(src: &str, add: &LawOp, rep: &mut Exercised) {
    let fail = law_op(TableAdd {
        at: at_range("'dd no such sheet'!A1:B2"),
        name: "Fail".into(),
        ..Default::default()
    });
    for plan in [[fail.clone(), add.clone()], [add.clone(), fail]] {
        let doc = private(src);
        let before = snapshot(&doc.path);
        assert!(
            law_run(&doc.path, &doc.path, &plan).is_err(),
            "a failing plan succeeded"
        );
        before
            .same(&doc.path)
            .unwrap_or_else(|e| panic!("a failing plan: {e}"));
        rep.atomic += 1;
    }
    for stage in [
        opc::STAGE_CREATE,
        opc::STAGE_WRITE,
        opc::STAGE_CHMOD,
        opc::STAGE_SYNC,
        opc::STAGE_CLOSE,
        opc::STAGE_RENAME,
    ] {
        for nth in [1, 2] {
            let doc = private(src);
            let before = snapshot(&doc.path);
            let (res, seen) = faulted(&doc.path, add, stage, nth);
            if seen < nth {
                continue;
            }
            assert!(
                res.is_err(),
                "commit succeeded with a fault at {stage} #{nth}"
            );
            before
                .same(&doc.path)
                .unwrap_or_else(|e| panic!("fault at {stage} #{nth}: {e}"));
            rep.atomic += 1;
        }
    }
    let doc = private(src);
    let before = snapshot(&doc.path);
    let (res, _) = faulted(&doc.path, add, opc::STAGE_DIR_SYNC, 0);
    assert!(
        res.is_ok(),
        "commit reported {:?} after the rename",
        res.err()
    );
    assert!(before.same(&doc.path).is_err(), "the plan wrote nothing");
}

/// without is the XML text with every element drop holds for left out.
fn without(xml: &[u8], drop: impl Fn(&str, Token) -> bool) -> String {
    let xml = std::str::from_utf8(xml).expect("a UTF-8 part");
    let (mut out, mut i) = (String::new(), 0);
    while i < xml.len() as i64 {
        let t = next(xml, i).unwrap();
        i = t.end;
        if t.is_element() && drop(xml, t) {
            i = element_end(xml, t).unwrap().1;
        } else {
            out += &xml[t.start as usize..t.end as usize];
        }
    }
    out
}

/// listed checks that changed names exactly the parts that differ between
/// the packages a and b (changed, added or deleted).
fn listed(a: &Parts, b: &Parts, changed: &[String]) {
    let names: BTreeSet<&str> = a.keys().chain(b.keys()).map(String::as_str).collect();
    let differ: BTreeSet<&str> = names
        .into_iter()
        .filter(|n| a.get(*n) != b.get(*n))
        .collect();
    let changed: BTreeSet<&str> = changed.iter().map(|p| p.trim_start_matches('/')).collect();
    assert_eq!(
        changed, differ,
        "the parts listed changed and those that did"
    );
}

/// Parts are the parts of a package by name.
type Parts = std::collections::BTreeMap<String, Vec<u8>>;

/// untouched checks the untargeted law of a table write from src to dst,
/// which changed the parts changed: every part but the sheet, its
/// relationships, the content types and the table part is byte for byte
/// the same; the sheet differs only in its tableParts, the relationships
/// only in a relationship to the table part, the content types only in its
/// override; and changed lists exactly what changed.
fn untouched(src: &str, dst: &str, sheet_part: &str, table_part: &str, changed: &[String]) {
    let (a, b) = (
        parts(&file_bytes(src)).unwrap(),
        parts(&file_bytes(dst)).unwrap(),
    );
    listed(&a, &b, changed);
    let rels_part = opc::rels_name(sheet_part);
    let [sheet, rels, table] =
        [sheet_part, &rels_part, table_part].map(|p| p.trim_start_matches('/'));
    let file = format!("/{}", table.rsplit('/').next().unwrap_or(table));
    let attr = |xml: &str, t: Token, name: &str| {
        find_attr(xml, t, name)
            .map(|a| a.value(xml).into_owned())
            .unwrap_or_default()
    };
    let own_rel = |xml: &str, t: Token| {
        t.name(xml) == "Relationship" && attr(xml, t, "Target").ends_with(&file)
    };
    // The table's override, and the sheet relationships part's when the
    // package has no Default for rels and the write made or dropped that
    // part (apache-poi InlineStrings.xlsx lists each rels part).
    let own_override = |xml: &str, t: Token| {
        let name = attr(xml, t, "PartName");
        t.name(xml) == "Override" && [table, rels].contains(&name.trim_start_matches('/'))
    };
    let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for name in names {
        let (x, y) = (a.get(name), b.get(name));
        if equal_fold(name, table) {
            continue;
        }
        if equal_fold(name, rels) && (x.is_none() || y.is_none()) {
            // Created or dropped: what is left besides the table's
            // relationship is no relationship.
            let rest = without(x.or(y).expect("a part of either package"), own_rel);
            assert!(
                !rest.contains("<Relationship "),
                "{name} holds other relationships: {rest}"
            );
            continue;
        }
        let same_without = |drop: &dyn Fn(&str, Token) -> bool| match (x, y) {
            (Some(x), Some(y)) => without(x, drop) == without(y, drop),
            _ => false,
        };
        if equal_fold(name, sheet) {
            assert!(
                same_without(&|xml, t| t.local(xml) == "tableParts"),
                "{name} changed outside its tableParts"
            );
        } else if equal_fold(name, rels) {
            assert!(
                same_without(&own_rel),
                "{name} changed beyond the table's relationship"
            );
        } else if name == "[Content_Types].xml" {
            assert!(
                same_without(&own_override),
                "{name} changed beyond the table's override"
            );
        } else {
            assert!(x == y, "untargeted part {name} changed");
        }
    }
}

/// SLOTS are the free places of tb_book the laws add tables at.
const SLOTS: [Slot; 4] = [
    ("Data!A1:D4", true),
    ("Other!K5:L6", false),
    ("Filt!E1:E3", false),
    ("Bad!A3:B4", false),
];

/// The table laws on the table workbook: T1 and T3 (both read by a formula
/// or a name: their deletes are refused), on the workbook without those
/// readers (deleted and added back), and four slots added.
#[test]
fn laws_tables() {
    let (mut rep, dir) = (Exercised::default(), TempDir::new());
    check_tables(
        &tb_book().write(&dir, "in.xlsx").unwrap(),
        &SLOTS,
        4,
        &mut rep,
    );
    let mut free = tb_book();
    free.defined_names = r#"<definedName name="Rate">0.2</definedName>"#.into();
    let other = &mut free.sheets[1];
    other.rows = other
        .rows
        .replacen(r#"<c r="D1"><f>SUM(T1[b])</f><v>3</v></c>"#, "", 1);
    other.tail = r#"<mergeCells count="1"><mergeCell ref="F1:G2"/></mergeCells>"#.into();
    check_tables(&free.write(&dir, "free.xlsx").unwrap(), &[], 4, &mut rep);
    let tables = (
        rep.targets,
        rep.identity,
        rep.delete_refused,
        rep.deleted_back,
        rep.style_gap,
    );
    let slots = (rep.added, rep.pairs, rep.sequence);
    assert!(
        tables == (4, 2, 2, 2, 1) && slots == (4, 4, 2) && rep.atomic >= 8,
        "laws exercised too little: {rep:?}"
    );
}
