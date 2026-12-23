//! The laws of sheet filters.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::{Suite, Target, TempDir};
use std::collections::HashMap;
use std::rc::Rc;
use xlsx_ops::{
    CustomFilter, FilterColumn, RangeDeleteAutoFilter, RangeSetAutoFilter, at_range, at_text,
};
use xlsx_read::AutoFilterEntry;

/// af_book is the filter workbook, its filters as the corpus stores them:
/// Budget's has no criteria but a button setting and a sort state
/// (libreoffice autofilterShowButton.xlsx, tdf95640.xlsx); Filtered's a
/// values list and two custom conditions (tdf140469.xlsx,
/// autofilter.xlsx), with the row they hide hidden; Plain has no filter
/// but a table T on E1:F3; Stale has no filter but the hidden name Excel
/// leaves when one is removed (apache-poi bug66827.xlsx).
fn af_book() -> Book {
    let sheet = |name: &str, dimension: &str, rows: &str, tail: &str| Sheet {
        name: name.into(),
        dimension: dimension.into(),
        rows: rows.into(),
        tail: tail.into(),
        ..Default::default()
    };
    let one = r#"<row r="1"><c r="A1"><v>1</v></c></row>"#;
    let table = r#"<table id="1" name="T" displayName="T" ref="E1:F3"><autoFilter ref="E1:F3"/><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns></table>"#;
    Book {
        defined_names: concat!(
            r#"<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Budget!$A$1:$C$5</definedName>"#,
            r#"<definedName name="_xlnm._FilterDatabase" localSheetId="1" hidden="1">Filtered!$A$1:$B$4</definedName>"#,
            r#"<definedName name="rate">0.2</definedName>"#,
            r#"<definedName name="_xlnm._FilterDatabase" localSheetId="3" hidden="1">Stale!$A$1:$B$9</definedName>"#
        )
        .into(),
        sheets: vec![
            sheet(
                "Budget",
                "A1:C5",
                r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="B1"><v>1</v></c></row><row r="5"><c r="C5"><v>2</v></c></row>"#,
                r#"<autoFilter ref="A1:C5"><filterColumn colId="1" hiddenButton="1"/><sortState ref="A2:C5"><sortCondition ref="B2:B5"/></sortState></autoFilter>"#,
            ),
            sheet(
                "Filtered",
                "A1:B4",
                r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Region</t></is></c></row><row r="3" hidden="1"><c r="B3"><v>1</v></c></row>"#,
                r#"<autoFilter ref="A1:B4"><filterColumn colId="0"><filters><filter val="East"/><filter val="A &amp; B"/></filters></filterColumn><filterColumn colId="1"><customFilters and="1"><customFilter operator="greaterThan" val="5"/><customFilter operator="lessThan" val="9"/></customFilters></filterColumn></autoFilter>"#,
            ),
            Sheet { tables: strings(&[table]), ..sheet("Plain", "A1", one, "") },
            sheet("Stale", "A1", one, ""),
        ],
        ..Default::default()
    }
}

/// send_back_auto_filter is the range.set_auto_filter that writes e as
/// read shows it.
fn send_back_auto_filter(e: &AutoFilterEntry) -> RangeSetAutoFilter {
    let columns: Vec<FilterColumn> = e
        .columns
        .iter()
        .map(|c| {
            let values = (!c.values.is_empty()).then(|| c.values.clone());
            let custom = c.custom.iter().map(|f| CustomFilter {
                operator: f.operator.clone().into(),
                value: f.value.clone(),
            });
            FilterColumn {
                column: c.column.clone(),
                blank: (values.is_some() || c.blank).then_some(c.blank),
                values,
                and: (!c.custom.is_empty()).then_some(c.and),
                custom: (!c.custom.is_empty()).then(|| custom.collect()),
            }
        })
        .collect();
    RangeSetAutoFilter {
        at: at_range(&e.at),
        columns: (!columns.is_empty()).then_some(columns),
    }
}

/// filter_databases returns, for each sheet of the workbook at path, the
/// area its first _xlnm._FilterDatabase name holds when the name's text is
/// exactly what range.set_auto_filter writes for that area (so a set there
/// leaves the workbook part as it is).
fn filter_databases(path: &str) -> gostd::Result<HashMap<String, String>> {
    let mut out = HashMap::new();
    for n in open_edit(path)?.defined_names()? {
        if n.sheet.is_empty()
            || !gostd::strings::equal_fold(&n.name, xlsx_edit::FILTER_DATABASE)
            || out.contains_key(&n.sheet)
        {
            continue;
        }
        let Some((_, body)) = n.text.rsplit_once('!') else {
            continue;
        };
        let Some((r, false)) = xlsx_formula::parse_ref_body(&body.replace('$', "")) else {
            continue;
        };
        if r.kind != xlsx_formula::RangeKind::Cells {
            continue;
        }
        let (r1, c1, r2, c2) = r.bounds();
        if xlsx_ops::filter_database_text(&n.sheet, xlsx_sheet::SheetBox { r1, c1, r2, c2 })
            == n.text
        {
            let area = xlsx_model::area(&n.sheet, r1, c1, r2, c2);
            out.insert(n.sheet, area);
        }
    }
    Ok(out)
}

/// auto_filters_suite is the sheet filter suite. Its targets are the
/// worksheets with a filter, and those without one whose
/// _xlnm._FilterDatabase name holds an area exactly as the op writes it
/// (Excel leaves the name when a filter is removed). A filter is varied by
/// deleting it (the name stays; a filter with criteria is refused), a
/// sheet without one by a filter at its name's area: neither touches a
/// part other than the sheet (the untargeted law compares every other
/// part). areas holds each sheet's name area (filter_databases).
fn auto_filters_suite(
    areas: HashMap<String, String>,
) -> Suite<'static, Option<AutoFilterEntry>, LawOp> {
    let areas: HashMap<String, String> = areas
        .into_iter()
        .map(|(name, at)| (xlsx_model::sheet_id(&name), at))
        .collect();
    Suite {
        name: "auto filters".into(),
        read: Box::new(|path| {
            let names = filter_databases(path)?;
            let mut out = Vec::new();
            for s in law_sheets(path)? {
                // A sheet whose filter read left out with a note (one it
                // cannot read) is not a target.
                let unread = s
                    .cells
                    .notes
                    .iter()
                    .any(|n| n.kind == xlsx_model::NOTE_AUTO_FILTER);
                if s.cells.auto_filter.is_some() || (names.contains_key(&s.name) && !unread) {
                    out.push((
                        Target {
                            part: s.part,
                            addr: xlsx_model::sheet_id(&s.name),
                        },
                        s.cells.auto_filter,
                    ));
                }
            }
            Ok(out)
        }),
        show: Box::new(|v| v.as_ref().map_or("none".into(), show_json)),
        set: Box::new(|t, v| match v {
            None => law_op(RangeDeleteAutoFilter {
                at: at_text(&t.addr),
            }),
            Some(e) => law_op(send_back_auto_filter(e)),
        }),
        vary: Box::new(move |_, t, cur| match cur {
            Some(_) => None,
            None => Some(AutoFilterEntry {
                at: areas[&t.addr].clone(),
                ..Default::default()
            }),
        }),
        apply: Box::new(law_apply),
        // The documented refusals: removing a filter with criteria, or a
        // filter at a stale name's area where a table now is.
        refused: Box::new(|e| {
            refusal(e).is_some_and(|e| {
                e.code == cli::CODE_OPERATION_FAILED
                    && (e.detail.starts_with("auto_filter ")
                        || e.message.contains("overlaps a table"))
            })
        }),
        units: Rc::new(xlsx_edit::Units),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| {
            law_op(RangeSetAutoFilter {
                at: at_range("'dd no such sheet'!A1:B2"),
                ..Default::default()
            })
        }),
        undo: None,
        sticky: None,
        budget: 4,
    }
}

/// The sheet filter suite on the filter workbook: every law, a filter
/// deleted, a filter set at a stale name's area and a filter with criteria
/// refused.
#[test]
fn laws_auto_filters() {
    let dir = TempDir::new();
    let areas = filter_databases(&af_book().write(&dir, "in.xlsx").unwrap()).unwrap();
    let rep = check_books(&auto_filters_suite(areas), &[af_book()], 91);
    let counts = (
        rep.targets,
        rep.inverse_ok,
        rep.inverse_refused,
        rep.identity_plans,
    );
    assert!(
        counts == (3, 2, 1, 1) && rep.atomic_plans > 0 && rep.sequence_pairs > 0,
        "laws exercised too little: {rep:?}"
    );
}

/// The suite's targets on the filter workbook are the two sheets with a
/// filter and Stale (its name holds A1:B9), not Plain.
#[test]
fn laws_auto_filters_targets() {
    assert_eq!(
        targets(&auto_filters_suite(HashMap::new()), &af_book()),
        ["sheet:Budget", "sheet:Filtered", "sheet:Stale"]
    );
}
