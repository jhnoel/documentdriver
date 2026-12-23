//! The laws of cell values.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use crate::*;
use gostd::strconv::quote;
use laws::{Suite, Target, TempDir};
use std::rc::Rc;
use xlsx_ops::{
    CellSet, CellValue, Grid, RangeSet, Spec, ValueKind, at_cell, at_range, boolean, date_of, err,
    fx, null, num, str,
};

/// cells_book is a workbook whose cells store values in the forms a writer
/// of this tool never produces, each read as a plain value or a formula: a
/// shared string, a formula with its cached value (and a calcChain naming
/// it), numbers stored as "10.0" and with trailing zeros, an error with
/// value metadata (an in-cell picture), a shared formula's master and
/// child, a date, a boolean, a t="str" formula result, a style-only cell,
/// an empty f with a cached error (read shows the value only) and a
/// two-cell array formula.
fn cells_book() -> Book {
    Book {
        sst: Some(strings(&["<t>label</t>", "<r><t>rich</t></r><r><rPr><b/></rPr><t> text</t></r>"])),
        xfs: vec![0, 14],
        calc_chain: r#"<c r="C1" i="1"/><c r="D2" i="1"/><c r="D3" i="1"/>"#.into(),
        sheets: vec![Sheet {
            name: "Data".into(),
            dimension: "A1:G3".into(),
            rows: concat!(
                r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1"><v>10.0</v></c><c r="C1"><f>B1*2</f><v>20</v></c>"#,
                r#"<c r="D1" t="e" vm="1"><v>#VALUE!</v></c><c r="E1" s="1"><v>45352</v></c><c r="F1" t="b"><v>1</v></c><c r="G1" t="e"><f></f><v>#N/A</v></c></row>"#,
                r#"<row r="2"><c r="A2" t="s"><v>1</v></c><c r="B2"><v>1589036664.030000</v></c>"#,
                r#"<c r="D2"><f t="shared" ref="D2:D3" si="0">B2+1</f><v>1589036665.03</v></c><c r="E2" s="1"/><c r="F2" t="str"><f>"a"&amp;"b"</f><v>ab</v></c><c r="G2"><f t="array" ref="G2:G3">B2:B3</f><v>1589036664.03</v></c></row>"#,
                r#"<row r="3"><c r="B3" t="n"><v>-0.50</v></c><c r="D3"><f t="shared" si="0"/><v>-0.5</v></c><c r="G3"><v>-0.5</v></c></row>"#
            )
            .into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// plain_book is cells_book without a calcChain, asking for a full
/// calculation on load: the inverse law's writes change the sheet only.
fn plain_book() -> Book {
    Book {
        calc_chain: String::new(),
        calc_pr: r#"<calcPr calcId="191029" fullCalcOnLoad="1"/>"#.into(),
        ..cells_book()
    }
}

/// law_cells returns the JSON of each cell read shows in the cells view,
/// for each worksheet of the workbook at path in tab order, in row-major
/// order.
fn law_cells(path: &str) -> gostd::Result<Vec<(Target, String)>> {
    let data = file_bytes(path);
    let mut out = Vec::new();
    for s in law_sheets(path)? {
        let request = xlsx_read::CellsRequest {
            sheet: xlsx_model::sheet_id(&s.name),
            ..Default::default()
        };
        let shown = show_json(&*xlsx_read::cells(&data, &request, &Default::default())?.cells);
        let mut cells = Vec::new();
        for (key, v) in gostd::json::raw_object(shown.as_bytes())? {
            let at = xlsx_formula::parse_cell(&key)
                .ok_or_else(|| gostd::errorf!("read shows cell {}", quote(&key)))?;
            cells.push((at.row, at.col, v));
        }
        cells.sort_by_key(|c| (c.0, c.1));
        out.extend(cells.into_iter().map(|(row, col, v)| {
            (
                Target {
                    part: s.part.clone(),
                    addr: xlsx_model::cell(&s.name, row, col),
                },
                v.as_str().to_string(),
            )
        }));
    }
    Ok(out)
}

/// send_back_value is the plan value of a cell read shows as shown: the
/// formula of {"f":...}, the value itself otherwise; None for what a plan
/// cannot send (a spill or array member, an array anchor).
fn send_back_value(shown: &str) -> Option<String> {
    if !shown.starts_with(r#"{"f":"#) {
        let member = shown.contains(r#""spill":"#)
            || shown.contains(r#""array":"#)
            || shown.starts_with(r#"{"v":"#);
        return (!member).then(|| shown.to_string());
    }
    let e = gostd::json::raw_object(shown.as_bytes()).ok()?;
    if e.contains_key("array") {
        return None;
    }
    gostd::json::parse_string(&e["f"]).ok().map(|f| quote(&f))
}

/// cell_set_of decodes cell.set of value (plan JSON) at addr, as a plan
/// from read's output would be. A value read shows that its own plan
/// refuses fails the test.
fn cell_set_of(addr: &str, value: &str) -> CellSet {
    let text = format!(
        r#"{{"ops":[{{"op":"cell.set","at":{},"value":{value}}}]}}"#,
        quote(addr)
    );
    let (plan, errs) = xlsx_ops::parse_plan(text.as_bytes());
    assert!(errs.is_empty(), "plan {text}: {errs}");
    let spec: &dyn std::any::Any = &*plan.expect("a plan without errors").ops[0].spec;
    spec.downcast_ref::<CellSet>().expect("a cell.set").clone()
}

/// cells_suite is the cell values suite: cell.set of every cell read
/// shows, sent back in the form read shows it (a formula cell as its
/// formula); a cell is varied by a new text.
fn cells_suite() -> Suite<'static, String, LawOp> {
    Suite {
        name: "cell values".into(),
        read: Box::new(|path| {
            Ok(law_cells(path)?
                .into_iter()
                .filter(|(_, v)| send_back_value(v).is_some())
                .collect())
        }),
        show: Box::new(String::clone),
        set: Box::new(|t, v| {
            law_op(cell_set_of(
                &t.addr,
                &send_back_value(v).expect("a value a plan can send"),
            ))
        }),
        vary: Box::new(|rng, _, cur| {
            let v = quote(&format!("law {}", rng.int_n(10000)));
            if v == *cur { quote("law +") } else { v }
        }),
        apply: Box::new(law_apply),
        refused: Box::new(|e| refusal(e).is_some_and(|e| e.code == cli::CODE_OPERATION_FAILED)),
        units: Rc::new(xlsx_edit::Units),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| {
            law_op(CellSet {
                at: at_cell("'dd no such sheet'!A1"),
                value: num(1.0),
            })
        }),
        undo: None,
        sticky: None,
        budget: 4,
    }
}

/// The cell values suite on the plain workbook: every law, with each
/// stored form written back as read shows it a no-op (the identity law
/// compares the whole file).
#[test]
fn laws_cell_values() {
    let rep = check_books(&cells_suite(), &[plain_book()], 41);
    let enough = rep.inverse_ok >= 3
        && rep.identity_plans == 1
        && rep.targets >= 12
        && rep.atomic_plans > 0
        && rep.sequence_pairs > 0;
    assert!(enough, "laws exercised too little: {rep:?}");
}

/// dry_run applies spec alone to the workbook at path without writing.
fn dry_run(path: &str, spec: impl Spec) -> gostd::Result<ApplyResult> {
    run(
        path,
        &mut xlsx_ops::new_plan(vec![Box::new(spec)]),
        &Options {
            dry_run: true,
            ..Default::default()
        },
    )
}

/// On cells_book (with a calcChain and no full calculation asked), each
/// cell read shows, written back alone with cell.set and all together with
/// range.set, saves nothing, reports no hazard and no changed unit; one
/// cell written with another value still writes.
#[test]
fn cell_identity_no_op() {
    let dir = TempDir::new();
    let p = cells_book().write(&dir, "in.xlsx").unwrap();
    let mut sent = 0;
    for (t, v) in law_cells(&p).unwrap() {
        // The array formula's anchor and member are below.
        let Some(value) = send_back_value(&v) else {
            continue;
        };
        sent += 1;
        let res = dry_run(&p, cell_set_of(&t.addr, &value))
            .unwrap_or_else(|e| panic!("{} = {value}: {e}", t.addr));
        let no_op = res.parts.is_empty() && res.hazards.is_empty() && res.changed_ids.is_empty();
        assert!(
            no_op,
            "{} = {value}: parts {:?}, hazards {:?}, changed {:?}; want a no-op",
            t.addr, res.parts, res.hazards, res.changed_ids
        );
    }
    assert!(sent >= 13, "only {sent} cells read");
    // The whole sheet at once, null for the cells read leaves out (E2's
    // style-only cell among them).
    let values = Grid(vec![
        vec![
            str("label"),
            num(10.0),
            fx("=B1*2"),
            err("#VALUE!"),
            date_of("2024-03-01"),
            boolean(true),
        ],
        vec![
            str("rich text"),
            num(1589036664.03),
            null(),
            fx("=B2+1"),
            null(),
            fx(r#"="a"&"b""#),
        ],
        vec![null(), num(-0.5), null(), fx("=B3+1"), null(), null()],
    ]);
    let before = file_bytes(&p);
    let res = law_run(
        &p,
        &p,
        &[law_op(RangeSet {
            at: at_range("Data!A1"),
            values,
        })],
    )
    .unwrap();
    let no_op = res.saved.is_empty() && res.hazards.is_empty() && res.changed_ids.is_empty();
    assert!(
        no_op,
        "range.set of what read shows: saved {:?}, hazards {:?}, changed {:?}",
        res.saved, res.hazards, res.changed_ids
    );
    assert!(
        file_bytes(&p) == before,
        "range.set of what read shows changed the file"
    );
    // An array formula's anchor sent back as itself does not cut it.
    let res = dry_run(
        &p,
        RangeSet {
            at: at_range("Data!G2"),
            values: Grid(vec![vec![fx("=B2:B3")]]),
        },
    )
    .unwrap();
    assert!(
        res.parts.is_empty(),
        "range.set of an array anchor's own formula: parts {:?}; want a no-op",
        res.parts
    );
    // A different value still writes (the check is not a blanket skip).
    let others: [(CellValue, ValueKind); 6] = [
        (str("Label"), ValueKind::String),
        (num(10.5), ValueKind::Number),
        (fx("=B1*3"), ValueKind::Formula),
        (err("#N/A"), ValueKind::Error),
        (date_of("2024-03-02"), ValueKind::Date),
        (boolean(false), ValueKind::Bool),
    ];
    for (col, (value, kind)) in (1..).zip(others) {
        assert!(value.kind == kind);
        let res = dry_run(
            &p,
            CellSet {
                at: at_cell(&xlsx_model::cell("Data", 1, col)),
                value,
            },
        )
        .unwrap();
        assert!(
            !res.parts.is_empty() && res.changed_ids.len() == 1,
            "another value into column {col}: parts {:?}, changed {:?}; want a write",
            res.parts,
            res.changed_ids
        );
    }
}
