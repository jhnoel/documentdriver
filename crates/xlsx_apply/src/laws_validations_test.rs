//! The laws of data validations.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::{Suite, Target};
use std::rc::Rc;
use xlsx_ops::{
    RangeDeleteValidation, RangeSetValidation, ValidationError, ValidationInput, at_sqref,
};
use xlsx_read::{ValidationEntry, ValidationPrompt};

/// DV_X14 is an Excel 2010 extension list holding one x14 list validation
/// on Other!A1:A3 from another sheet (the form of ClosedXML's
/// ValidationWithSheetReference.xlsx in the corpus).
const DV_X14: &str = concat!(
    r#"<extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">"#,
    r#"<x14:dataValidations count="1" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:dataValidation type="list" allowBlank="1" showInputMessage="1" showErrorMessage="1">"#,
    r#"<x14:formula1><xm:f>Budget!$H$1:$H$3</xm:f></x14:formula1><xm:sqref>A1:A3</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>"#
);

/// dv_book is the validation workbook. Budget holds a typed list on A2:A10
/// and C2 with an input message, an error alert and an imeMode the tool
/// does not model; a whole-number range on B2:B5; a list from H1:H3 on D2;
/// a custom formula on E2:E5 with a warning; a decimal bound on F1 with an
/// information alert. Other holds an input message only (type absent) on
/// B1, and end (DV_X14 or nothing) after its margins.
fn dv_book(end: &str) -> Book {
    Book {
        sheets: vec![
            Sheet {
                name: "Budget".into(),
                dimension: "A1:H3".into(),
                rows: concat!(
                    r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Who</t></is></c><c r="H1" t="inlineStr"><is><t>a</t></is></c></row>"#,
                    r#"<row r="2"><c r="B2"><v>5</v></c><c r="H2" t="inlineStr"><is><t>b</t></is></c></row><row r="3"><c r="H3" t="inlineStr"><is><t>c</t></is></c></row>"#
                )
                .into(),
                tail: concat!(
                    r#"<dataValidations count="5">"#,
                    r#"<dataValidation type="list" allowBlank="1" showInputMessage="1" showErrorMessage="1" errorTitle="No" error="Pick one" promptTitle="Who" prompt="Male or Female" sqref="A2:A10 C2" imeMode="off"><formula1>"Male,Female"</formula1></dataValidation>"#,
                    r#"<dataValidation type="whole" operator="between" allowBlank="1" showErrorMessage="1" sqref="B2:B5"><formula1>0</formula1><formula2>100</formula2></dataValidation>"#,
                    r#"<dataValidation type="list" showErrorMessage="1" sqref="D2"><formula1>$H$1:$H$3</formula1></dataValidation>"#,
                    r#"<dataValidation type="custom" errorStyle="warning" showErrorMessage="1" error="E must be &gt; 0" sqref="E2:E5"><formula1>E2&gt;0</formula1></dataValidation>"#,
                    r#"<dataValidation type="decimal" errorStyle="information" operator="greaterThan" sqref="F1"><formula1>0.5</formula1></dataValidation>"#,
                    r#"</dataValidations>"#
                )
                .into(),
                ..Default::default()
            },
            Sheet {
                name: "Other".into(),
                dimension: "A1".into(),
                rows: r#"<row r="1"><c r="A1"><v>5</v></c></row>"#.into(),
                tail: r#"<dataValidations count="1"><dataValidation showInputMessage="1" promptTitle="Note" prompt="Any value" sqref="B1"/></dataValidations>"#.into(),
                end: end.into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// send_back_validation is the range.set_validation that writes e at the
/// ranges at as read shows it.
fn send_back_validation(at: &str, e: &ValidationEntry) -> RangeSetValidation {
    RangeSetValidation {
        at: at_sqref(at),
        type_: e.type_.clone().into(),
        operator: text(&e.operator).map(Into::into),
        formula1: text(&e.formula1),
        formula2: text(&e.formula2),
        items: (!e.items.is_empty()).then(|| e.items.clone()),
        allow_blank: flag(e.allow_blank),
        show_drop_down: flag(e.show_drop_down),
        show_input_message: flag(e.show_input_message),
        show_error_message: flag(e.show_error_message),
        prompt: e.prompt.as_ref().map(|p| ValidationInput {
            title: text(&p.title),
            text: text(&p.text),
        }),
        error: e.error.as_ref().map(|a| ValidationError {
            style: text(&a.style).map(Into::into),
            title: text(&a.title),
            text: text(&a.text),
        }),
    }
}

/// sendable reports whether validation k of one sheet's list can be sent
/// back as one range.set_validation that changes nothing: one whose values
/// a rule refuses (a stored formula with a leading "=", overlapping areas,
/// an over-long list), or whose areas meet another validation's, is not.
fn sendable(all: &[ValidationEntry], k: usize) -> bool {
    let at = &all[k].at;
    let meets = all
        .iter()
        .enumerate()
        .any(|(j, other)| j != k && areas_meet(&other.at, at));
    broken_rule("range.set_validation", &send_back_validation(at, &all[k])).is_none() && !meets
}

/// validations_suite is the data validation suite: range.set_validation on
/// every sendable validation read shows (its value the entry without its
/// ranges), and on each worksheet's probe cell when no validation covers
/// it (none: its write is range.delete_validation, a no-op). A validation
/// is varied by a new input message title, the probe by a list of its own:
/// neither touches a part other than the sheet.
fn validations_suite() -> Suite<'static, Option<ValidationEntry>, LawOp> {
    Suite {
        name: "validations".into(),
        read: Box::new(|path| {
            let mut out = Vec::new();
            for s in law_sheets(path)? {
                let all = &s.cells.validations;
                let target = |addr: &str| Target {
                    part: s.part.clone(),
                    addr: addr.into(),
                };
                for (_, e) in all.iter().enumerate().filter(|(k, _)| sendable(all, *k)) {
                    out.push((
                        target(&e.at),
                        Some(ValidationEntry {
                            at: String::new(),
                            ..e.clone()
                        }),
                    ));
                }
                let probe = probe_of(&s.name);
                if !all.iter().any(|e| areas_meet(&e.at, &probe)) {
                    out.push((target(&probe), None));
                }
            }
            Ok(out)
        }),
        show: Box::new(|v| v.as_ref().map_or("none".into(), show_json)),
        set: Box::new(|t, v| match v {
            None => law_op(RangeDeleteValidation {
                at: at_sqref(&t.addr),
            }),
            Some(e) => law_op(send_back_validation(&t.addr, e)),
        }),
        vary: Box::new(|rng, _, cur| {
            let mut title = format!("law {}", rng.int_n(10000));
            let Some(cur) = cur else {
                return Some(ValidationEntry {
                    type_: "list".into(),
                    items: vec![title, "b".into()],
                    show_error_message: true,
                    ..Default::default()
                });
            };
            let old = cur.prompt.clone().unwrap_or_default();
            if old.title == title {
                title.push('+');
            }
            Some(ValidationEntry {
                prompt: Some(ValidationPrompt {
                    title,
                    text: old.text,
                }),
                ..cur.clone()
            })
        }),
        apply: Box::new(law_apply),
        // The documented refusal to write over an extension-list (x14)
        // validation.
        refused: Box::new(|e| {
            refusal(e).is_some_and(|e| {
                e.code == cli::CODE_OPERATION_FAILED && e.message.contains("extension-list (x14)")
            })
        }),
        units: Rc::new(xlsx_edit::Units),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| {
            law_op(RangeSetValidation {
                at: at_sqref("'dd no such sheet'!A1"),
                type_: "none".into(),
                ..Default::default()
            })
        }),
        undo: None,
        sticky: None,
        budget: 3,
    }
}

/// The validations suite on the validation workbook (with and without its
/// x14 list) and on a workbook without validations: every law, and at
/// least one varied validation and one varied probe read back.
#[test]
fn laws_validations() {
    let rep = check_books(
        &validations_suite(),
        &[dv_book(DV_X14), dv_book(""), v2_book()],
        51,
    );
    let enough = rep.inverse_ok >= 6
        && rep.identity_plans == 3
        && rep.atomic_plans > 0
        && rep.sequence_pairs > 0;
    assert!(enough, "laws exercised too little: {rep:?}");
}

/// The suite's targets on the validation workbook are its six validations
/// and the two probes.
#[test]
fn laws_validations_targets() {
    let want = [
        "Budget!A2:A10 C2",
        "Budget!B2:B5",
        "Budget!D2",
        "Budget!E2:E5",
        "Budget!F1",
        "Budget!XFD1048576",
        "Other!B1",
        "Other!XFD1048576",
    ];
    assert_eq!(targets(&validations_suite(), &dv_book(DV_X14)), want);
}
