//! What the xlsx law suites share: operations as the harness carries them,
//! the sheets of a workbook as read shows them, and the end-to-end
//! workbook.
use crate::testbook::{Book, Sheet};
use crate::*;
use gostd::{Error, Result};
use laws::{Report, Suite, TempDir};
use std::rc::Rc;
use xlsx_ops::Spec;

/// PROBE_ROW and PROBE_COL are the cell each worksheet offers as a target
/// without the property (when none covers it): the last cell of the grid.
pub(crate) const PROBE_ROW: i64 = 1048576;
pub(crate) const PROBE_COL: i64 = 16384;

/// LawOp is one operation a law applies, made anew for each plan.
pub(crate) type LawOp = Rc<dyn Fn() -> Box<dyn Spec>>;

/// law_op is the operation spec.
pub(crate) fn law_op(spec: impl Spec + Clone + 'static) -> LawOp {
    Rc::new(move || Box::new(spec.clone()))
}

/// law_run applies ops as one plan to src, writing dst (in place when dst
/// is src), through run.
pub(crate) fn law_run(src: &str, dst: &str, ops: &[LawOp]) -> Result<ApplyResult> {
    law_run_by("Ada", src, dst, ops)
}

/// law_run_by is law_run of a plan by author.
pub(crate) fn law_run_by(author: &str, src: &str, dst: &str, ops: &[LawOp]) -> Result<ApplyResult> {
    let out = if dst == src {
        String::new()
    } else {
        dst.to_string()
    };
    let mut plan = xlsx_ops::new_plan(ops.iter().map(|op| op()).collect());
    plan.author = author.into();
    run(
        src,
        &mut plan,
        &Options {
            out,
            ..Default::default()
        },
    )
}

/// law_apply is law_run for a suite, which reads the file instead of the
/// result.
pub(crate) fn law_apply(src: &str, dst: &str, ops: &[LawOp]) -> Result<()> {
    law_run(src, dst, ops).map(drop)
}

/// book_run applies ops as one plan to book and returns the parts of the
/// workbook written (of book itself when the plan writes nothing).
pub(crate) fn book_run(
    book: &Book,
    ops: &[LawOp],
) -> Result<std::collections::BTreeMap<String, String>> {
    let dir = TempDir::new();
    let (src, dst) = (book.write(&dir, "in.xlsx")?, dir.file("out.xlsx"));
    let res = law_run(&src, &dst, ops)?;
    let parts = laws::parts(if res.saved.is_empty() { &src } else { &dst })?;
    Ok(parts
        .into_iter()
        .map(|(name, body)| (name, String::from_utf8_lossy(&body).into_owned()))
        .collect())
}

/// refusal is the contract error in e, None for any other error.
pub(crate) fn refusal(e: &Error) -> Option<cli::Error> {
    e.with_as::<cli::Error, _>(cli::Error::clone)
}

/// file_bytes is the bytes of the file at path.
pub(crate) fn file_bytes(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// open_edit opens the workbook at path in the edit layer.
pub(crate) fn open_edit(path: &str) -> Result<Rc<xlsx_edit::Workspace>> {
    xlsx_edit::new(&opc::open_bytes(&file_bytes(path), opc::default_limits())?)
}

/// LawSheet is a worksheet as the laws need it: its name, its part and
/// what read shows of it.
pub(crate) struct LawSheet {
    pub name: String,
    pub part: String,
    pub cells: xlsx_read::CellsResult,
}

/// law_sheets returns the worksheets of the workbook at path in tab order.
/// A chartsheet, or a sheet read cannot scan, is left out.
pub(crate) fn law_sheets(path: &str) -> Result<Vec<LawSheet>> {
    let data = file_bytes(path);
    let ws = open_edit(path)?.sheets();
    let mut out = Vec::new();
    for s in xlsx_read::workbook(&data, &Default::default())?.sheets {
        let Some(r) = ws.iter().find(|r| r.name == s.name) else {
            continue;
        };
        // Limit 0: --limit counts the lists too, so a limited read would
        // page them with the rows.
        let request = xlsx_read::CellsRequest {
            range: xlsx_model::rows(&s.name, 1, PROBE_ROW),
            limit: 0,
            ..Default::default()
        };
        let Ok(cells) = xlsx_read::cells(&data, &request, &Default::default()) else {
            continue;
        };
        if cells.sheet == xlsx_model::sheet_id(&s.name)
            && !cells
                .notes
                .iter()
                .any(|n| n.kind == xlsx_model::NOTE_SHEET_KIND)
        {
            out.push(LawSheet {
                name: s.name,
                part: r.part.clone(),
                cells,
            });
        }
    }
    Ok(out)
}

/// areas_meet reports whether any area of the ranges a shares a cell with
/// any of b.
pub(crate) fn areas_meet(a: &str, b: &str) -> bool {
    let b = xlsx_ops::at_sqref(b).areas;
    xlsx_ops::at_sqref(a)
        .areas
        .iter()
        .any(|x| b.iter().any(|y| x.meets(*y)))
}

/// probe_of is the address of the probe cell of the sheet name.
pub(crate) fn probe_of(name: &str) -> String {
    xlsx_model::cell(name, PROBE_ROW, PROBE_COL)
}

/// broken_rule is the message of the first rule of the operation name that
/// spec breaks.
pub(crate) fn broken_rule(name: &str, spec: &dyn Spec) -> Option<String> {
    let def = xlsx_ops::lookup(name).expect("an operation of the table");
    def.rules
        .iter()
        .find(|r| (r.bad)(spec))
        .map(|r| r.msg.clone())
}

/// text is s as an optional field, None for "".
pub(crate) fn text(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_string())
}

/// flag is v as an optional field, None for false.
pub(crate) fn flag(v: bool) -> Option<bool> {
    v.then_some(true)
}

/// show_json is v as read's JSON.
pub(crate) fn show_json(v: &impl gostd::json::ToJson) -> String {
    match cli::marshal(v) {
        Ok(b) => String::from_utf8(b).expect("JSON is UTF-8"),
        Err(e) => e.to_string(),
    }
}

/// same_sequence checks that [a, b] as one plan and [a] then [b] write the
/// same parts from the workbook at src, and returns the parts written.
pub(crate) fn same_sequence(
    src: &str,
    a: &LawOp,
    b: &LawOp,
) -> std::collections::BTreeMap<String, Vec<u8>> {
    let dir = TempDir::new();
    let (one, two) = (dir.file("one.xlsx"), dir.file("two.xlsx"));
    law_run(src, &one, &[a.clone(), b.clone()]).unwrap_or_else(|e| panic!("[a, b]: {e}"));
    law_run(src, &two, std::slice::from_ref(a)).unwrap_or_else(|e| panic!("[a]: {e}"));
    law_run(&two, &two, std::slice::from_ref(b)).unwrap_or_else(|e| panic!("[a] then [b]: {e}"));
    laws::same_parts(&one, &two, "")
        .unwrap_or_else(|e| panic!("sequencing: [a, b] and [a] then [b]: {e}"));
    laws::parts(&one).unwrap()
}

/// check_books runs suite on each book, the first with seed and each next
/// one with the seed after, and returns what the checks exercised together.
pub(crate) fn check_books<V: Clone>(suite: &Suite<V, LawOp>, books: &[Book], seed: u64) -> Report {
    let mut sum = Report::default();
    for (seed, book) in (seed..).zip(books) {
        let dir = TempDir::new();
        let r = suite.check(&book.write(&dir, "in.xlsx").unwrap(), seed);
        sum.unreadable += r.unreadable;
        sum.targets += r.targets;
        sum.identity_plans += r.identity_plans;
        sum.inverse_ok += r.inverse_ok;
        sum.inverse_refused += r.inverse_refused;
        sum.atomic_plans += r.atomic_plans;
        sum.atomic_stages += r.atomic_stages;
        sum.undo_plans += r.undo_plans;
        sum.undo_sticky += r.undo_sticky;
        sum.undo_refused += r.undo_refused;
        sum.sequence_pairs += r.sequence_pairs;
    }
    sum
}

/// targets are the addresses of suite's targets on book.
pub(crate) fn targets<V>(suite: &Suite<V, LawOp>, book: &Book) -> Vec<String> {
    let dir = TempDir::new();
    let vals = (suite.read)(&book.write(&dir, "in.xlsx").unwrap()).unwrap();
    vals.into_iter().map(|(t, _)| t.addr).collect()
}

/// strings is list as owned strings, for a book's lists.
pub(crate) fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// v2_book is the end-to-end workbook. Budget: shared strings, an inline
/// string, formulas with cached values, a column width, a merge. Other: a
/// formula naming Budget. Two defined names, a calcChain.
pub(crate) fn v2_book() -> Book {
    Book {
        calc_pr: r#"<calcPr calcId="191029"/>"#.into(),
        calc_chain: r#"<c r="C1" i="1"/><c r="A4" i="1"/><c r="A1" i="2"/>"#.into(),
        sst: Some(strings(&["<t>Item</t>", "<t>Cost</t>", "<t>apple pie</t>"])),
        defined_names: r#"<definedName name="Rate">0.2</definedName><definedName name="Costs">Budget!$B$2:$B$3</definedName>"#.into(),
        sheets: vec![
            Sheet {
                name: "Budget".into(),
                dimension: "A1:E4".into(),
                head: r#"<cols><col min="1" max="1" width="20" customWidth="1"/></cols>"#.into(),
                rows: concat!(
                    r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1"><f>SUM(B2:B3)</f><v>30</v></c></row>"#,
                    r#"<row r="2"><c r="A2" t="s"><v>2</v></c><c r="B2"><v>10</v></c></row>"#,
                    r#"<row r="3"><c r="A3" t="inlineStr"><is><t>apple tart</t></is></c><c r="B3"><v>20</v></c></row>"#,
                    r#"<row r="4"><c r="A4"><f>B2*2</f><v>20</v></c></row>"#
                )
                .into(),
                tail: r#"<mergeCells count="1"><mergeCell ref="D1:E1"/></mergeCells>"#.into(),
                ..Default::default()
            },
            Sheet {
                name: "Other".into(),
                dimension: "A1:B1".into(),
                rows: r#"<row r="1"><c r="A1"><f>Budget!B2+1</f><v>11</v></c><c r="B1"><v>5</v></c></row>"#.into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}
