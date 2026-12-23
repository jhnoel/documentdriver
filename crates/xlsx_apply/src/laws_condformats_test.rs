//! The laws of conditional formats.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::{Suite, Target};
use std::collections::HashMap;
use std::rc::Rc;
use xlsx_ops::{
    CondDxf, CondRule, RangeDeleteConditionalFormat, RangeSetConditionalFormat, at_sqref,
};
use xlsx_read::{CondFormatEntry, CondRuleEntry};

/// CF_X14 is an Excel 2010 extension list holding one x14 data bar on
/// Other!B1:B5 (the form of apache-poi's
/// NewStyleConditionalFormattings.xlsx in the corpus).
const CF_X14: &str = concat!(
    r#"<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">"#,
    r#"<x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:cfRule type="dataBar" priority="9" id="{9B4F274F-F774-40EE-9C50-A8B810847010}">"#,
    r#"<x14:dataBar minLength="0" maxLength="100"><x14:cfvo type="autoMin"/><x14:cfvo type="autoMax"/></x14:dataBar></x14:cfRule><xm:sqref>B1:B5</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>"#
);

/// CF_DXFS are the books' dxfs: Excel's "light red fill with dark red
/// text" (apache-poi NewStyleConditionalFormattings.xlsx), a bold, not
/// italic, thin-bordered format (apache-poi
/// ConditionalFormattingSamples.xlsx, dxf 61), and a yellow fill with a
/// font size and a theme colour read cannot show.
const CF_DXFS: [&str; 3] = [
    r#"<dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf>"#,
    r#"<dxf><font><b/><i val="0"/></font><border><left style="thin"><color auto="1"/></left><right style="thin"><color auto="1"/></right><top style="thin"><color auto="1"/></top><bottom style="thin"><color auto="1"/></bottom></border></dxf>"#,
    r#"<dxf><font><sz val="9"/><color theme="1"/></font><fill><patternFill><bgColor rgb="FFFFEB9C"/></patternFill></fill></dxf>"#,
];

/// cf_book is the conditional formatting workbook. Budget holds two cellIs
/// rules on B2:B10, an expression rule over two areas, a text rule as
/// Excel stores it, a top10 and an aboveAverage rule on F1:F20, a
/// duplicate rule on G1:G5 and a color scale (read-only) on H2:H10. Other
/// holds a unique rule on A1:A5, and end (CF_X14 or nothing) after its
/// margins.
fn cf_book(end: &str) -> Book {
    Book {
        dxfs: strings(&CF_DXFS),
        sheets: vec![
            Sheet {
                name: "Budget".into(),
                dimension: "A1:H3".into(),
                rows: r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="H1"><v>50</v></c></row><row r="2"><c r="B2"><v>120</v></c></row>"#.into(),
                tail: concat!(
                    r#"<conditionalFormatting sqref="B2:B10"><cfRule type="cellIs" dxfId="0" priority="2" operator="greaterThan"><formula>100</formula></cfRule>"#,
                    r#"<cfRule type="cellIs" dxfId="1" priority="3" operator="between"><formula>10</formula><formula>$H$1</formula></cfRule></conditionalFormatting>"#,
                    r#"<conditionalFormatting sqref="C2:C10 E2"><cfRule type="expression" dxfId="2" priority="1" stopIfTrue="1"><formula>MOD(ROW(C2),2)=0</formula></cfRule></conditionalFormatting>"#,
                    r#"<conditionalFormatting sqref="D2:D10"><cfRule type="containsText" dxfId="0" priority="4" operator="containsText" text="Grain"><formula>NOT(ISERROR(SEARCH("Grain",D2)))</formula></cfRule></conditionalFormatting>"#,
                    r#"<conditionalFormatting sqref="F1:F20"><cfRule type="top10" dxfId="1" priority="5" bottom="1" rank="3"/><cfRule type="aboveAverage" dxfId="2" priority="6" aboveAverage="0" stdDev="1"/></conditionalFormatting>"#,
                    r#"<conditionalFormatting sqref="G1:G5"><cfRule type="duplicateValues" dxfId="0" priority="7"/></conditionalFormatting>"#,
                    r#"<conditionalFormatting sqref="H2:H10"><cfRule type="colorScale" priority="8"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFF8696B"/><color rgb="FF63BE7B"/></colorScale></cfRule></conditionalFormatting>"#
                )
                .into(),
                ..Default::default()
            },
            Sheet {
                name: "Other".into(),
                dimension: "A1".into(),
                rows: r#"<row r="1"><c r="A1"><v>5</v></c></row>"#.into(),
                tail: r#"<conditionalFormatting sqref="A1:A5"><cfRule type="uniqueValues" dxfId="2" priority="1"/></conditionalFormatting>"#.into(),
                end: end.into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// CF_SHARED are blocks that share or overlap ranges, in document order:
///
///   - 0-2: three blocks at D20, one cell_is rule each, as LibreOffice
///     writes them (libreoffice-core tdf148820.xlsx: five);
///   - 3-4: overlapping blocks A7:D7 and A7 (tdf170298.xlsx: A7:AP7 and
///     A7, in the other order);
///   - 5: two rules sharing priority 6 (closedxml
///     TemplateWithTableSourcePivotTables.xlsx);
///   - 6-7: cell_is rules with more formulas than their operator takes,
///     one of them empty (closedxml Extra_formulas_CellIs_type.xlsx), the
///     first beside a duplicate_values rule;
///   - 8-9: two blocks at E5 sharing priority 9 (LibreOffice writes blocks
///     sharing priorities: libreoffice-core formats.xlsx).
const CF_SHARED: &str = concat!(
    r#"<conditionalFormatting sqref="D20"><cfRule type="cellIs" priority="1" stopIfTrue="1" operator="equal"><formula>"A"</formula></cfRule></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="D20"><cfRule type="cellIs" priority="2" stopIfTrue="1" operator="equal"><formula>"B"</formula></cfRule></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="D20"><cfRule type="cellIs" priority="3" stopIfTrue="1" operator="equal"><formula>"C"</formula></cfRule></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="A7:D7"><cfRule type="expression" dxfId="1" priority="4"><formula>AND(A$6&lt;&gt;"Growth",A$6&lt;&gt;"")</formula></cfRule></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="A7"><cfRule type="expression" priority="5" aboveAverage="0" equalAverage="0" bottom="0" percent="0" rank="0" text="" dxfId="0"><formula>AND(NOT(ISBLANK(A$6)),ISBLANK(A7))</formula></cfRule></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="A2:D2"><cfRule type="expression" priority="6"><formula>$F2="Real"</formula></cfRule><cfRule type="expression" priority="6"><formula>$F2="Nominal"</formula></cfRule></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="B30"><cfRule type="cellIs" dxfId="0" priority="7" operator="between"><formula>$D$2</formula><formula>$E$2</formula><formula>$F$2</formula></cfRule><cfRule type="duplicateValues" priority="10"/></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="B31"><cfRule type="cellIs" dxfId="0" priority="8" operator="notBetween"><formula></formula><formula>$D$3</formula><formula>$E$3</formula></cfRule></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="E5"><cfRule type="uniqueValues" priority="9"/></conditionalFormatting>"#,
    r#"<conditionalFormatting sqref="E5"><cfRule type="duplicateValues" priority="9"/></conditionalFormatting>"#
);

/// cf_shared_book is a workbook whose sheet Shared holds CF_SHARED.
fn cf_shared_book() -> Book {
    let rows = r#"<row r="1"><c r="A1"><v>1</v></c></row>"#;
    let shared = Sheet {
        name: "Shared".into(),
        dimension: "A1".into(),
        rows: rows.into(),
        tail: CF_SHARED.into(),
        ..Default::default()
    };
    Book {
        dxfs: strings(&CF_DXFS),
        sheets: vec![shared],
        ..Default::default()
    }
}

/// send_back_cond_format is the range.set_conditional_format that writes e
/// at the ranges at as read shows it.
fn send_back_cond_format(at: &str, e: &CondFormatEntry) -> RangeSetConditionalFormat {
    let rule = |r: &CondRuleEntry| CondRule {
        type_: r.type_.clone().into(),
        priority: Some(r.priority),
        operator: text(&r.operator).map(Into::into),
        formulas: r.formulas.clone(),
        text: text(&r.text),
        rank: r.rank,
        percent: flag(r.percent),
        bottom: flag(r.bottom),
        above_average: r.above_average,
        equal_average: flag(r.equal_average),
        std_dev: r.std_dev,
        dxf: r.dxf.as_ref().map(|d| CondDxf {
            bold: d.bold,
            italic: d.italic,
            underline: d.underline,
            color: d.color.clone().map(cli::Rgb),
            fill: d.fill.clone().map(cli::Rgb),
            border: d.border.clone().map(Into::into),
            border_color: d.border_color.clone().map(cli::Rgb),
        }),
        stop_if_true: flag(r.stop_if_true),
    };
    RangeSetConditionalFormat {
        at: at_sqref(at),
        rules: e.rules.iter().map(rule).collect(),
    }
}

/// addrs returns the law targets' addresses of one sheet's blocks: each
/// block's at, then "#" and its rules' priorities, and "#n" for the nth
/// block with the same (LibreOffice writes blocks sharing areas and
/// priorities), so that blocks at one range are told apart. at_of takes
/// the range back.
fn addrs(all: &[CondFormatEntry]) -> Vec<String> {
    let mut seen = HashMap::new();
    let addr = |e: &CondFormatEntry| {
        let priorities: Vec<String> = e.rules.iter().map(|r| r.priority.to_string()).collect();
        let key = format!("{}#{}", e.at, priorities.join(","));
        let n = seen.entry(key.clone()).and_modify(|n| *n += 1).or_insert(1);
        if *n > 1 { format!("{key}#{n}") } else { key }
    };
    all.iter().map(addr).collect()
}

/// at_of returns the range of a law target's address (addrs).
fn at_of(addr: &str) -> &str {
    addr.split('#').next().unwrap_or_default()
}

/// refused reports whether err is a documented refusal the inverse law
/// counts: a write over an extension-list (x14) conditional format, the
/// replacement of a rule shown in full but read-only (a stored formula
/// that is not Excel's form, markup the tool does not model), a changed
/// rule whose stored formulas or shared priority read shows but a new rule
/// may not have, or a change to one of two blocks at one range that share
/// a priority (the entry names both).
fn refused(err: &gostd::Error) -> bool {
    let Some(e) = refusal(err) else { return false };
    let (code, message) = (&*e.code, &*e.message);
    if code == cli::CODE_OPERATION_FAILED {
        return [
            "extension-list (x14)",
            "read-only",
            "several conditional formats",
        ]
        .iter()
        .any(|s| message.contains(s));
    }
    code == cli::CODE_INVALID_OPERATION
        && [
            "a cell_is rule takes",
            "each formula must be",
            "a priority must be",
        ]
        .iter()
        .any(|s| message.starts_with(s))
}

/// cond_formats_suite is the conditional formatting suite:
/// range.set_conditional_format on every sendable block read shows (its
/// value the entry without its ranges; blocks sharing a range told apart
/// by their rules' priorities, addrs), and on each worksheet's probe cell
/// when no block covers it (none: its write is
/// range.delete_conditional_format, a no-op). A block is sendable unless a
/// rule has a read-only type or the op refuses it (overlapping areas); one
/// sharing or overlapping another's cells is: its rules' priorities name
/// it. A block is varied by toggling its first rule's stop_if_true, the
/// probe by a cell_is rule of its own without a dxf, at a priority no
/// corpus sheet reaches: neither touches a part other than the sheet (a
/// new dxf would touch styles).
fn cond_formats_suite(budget: usize) -> Suite<'static, Option<CondFormatEntry>, LawOp> {
    Suite {
        name: "conditional formats".into(),
        read: Box::new(|path| {
            let mut out = Vec::new();
            for s in law_sheets(path)? {
                let all = &s.cells.conditional_formats;
                let probe = probe_of(&s.name);
                let target = |addr: String| Target {
                    part: s.part.clone(),
                    addr,
                };
                for (e, addr) in all.iter().zip(addrs(all)) {
                    let back = send_back_cond_format(&e.at, e);
                    let read_only = |r: &CondRule| r.type_.stored().is_empty();
                    if back.rules.iter().any(read_only)
                        || broken_rule("range.set_conditional_format", &back).is_some()
                    {
                        continue;
                    }
                    // The probe's block, once a set wrote it, keeps the
                    // probe's address.
                    let addr = if e.at == probe { probe.clone() } else { addr };
                    out.push((
                        target(addr),
                        Some(CondFormatEntry {
                            at: String::new(),
                            ..e.clone()
                        }),
                    ));
                }
                if !all.iter().any(|e| areas_meet(&e.at, &probe)) {
                    out.push((target(probe), None));
                }
            }
            Ok(out)
        }),
        show: Box::new(|v| v.as_ref().map_or("none".into(), show_json)),
        set: Box::new(|t, v| match v {
            None => law_op(RangeDeleteConditionalFormat {
                at: at_sqref(&t.addr),
            }),
            Some(e) => law_op(send_back_cond_format(at_of(&t.addr), e)),
        }),
        vary: Box::new(|rng, _, cur| {
            let Some(cur) = cur else {
                // A priority far above any a corpus sheet holds.
                let priority = 1000000 + rng.int_n(10000);
                let formulas = vec![format!("={}", rng.int_n(10000))];
                let rule = CondRuleEntry {
                    type_: "cell_is".into(),
                    priority,
                    operator: "greater_than".into(),
                    formulas,
                    ..Default::default()
                };
                return Some(CondFormatEntry {
                    rules: vec![rule],
                    ..Default::default()
                });
            };
            let mut e = cur.clone();
            e.rules[0].stop_if_true = !e.rules[0].stop_if_true;
            Some(e)
        }),
        apply: Box::new(law_apply),
        refused: Box::new(refused),
        units: Rc::new(xlsx_edit::Units),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| {
            let rules = vec![CondRule {
                type_: "unique_values".into(),
                ..Default::default()
            }];
            law_op(RangeSetConditionalFormat {
                at: at_sqref("'dd no such sheet'!A1"),
                rules,
            })
        }),
        undo: None,
        sticky: None,
        budget,
    }
}

/// The conditional formatting suite on the conditional formatting workbook
/// (with and without its x14 data bar) and on a workbook without
/// conditional formats: every law, and at least one varied block and one
/// varied probe read back.
#[test]
fn laws_cond_formats() {
    let rep = check_books(
        &cond_formats_suite(3),
        &[cf_book(CF_X14), cf_book(""), v2_book()],
        71,
    );
    let enough = rep.inverse_ok >= 6
        && rep.identity_plans == 3
        && rep.atomic_plans > 0
        && rep.sequence_pairs > 0;
    assert!(enough, "laws exercised too little: {rep:?}");
}

/// The suite's targets on the conditional formatting workbook are its
/// sendable blocks (all but the color scale), each at its range and its
/// rules' priorities, and the two probes.
#[test]
fn laws_cond_formats_targets() {
    let want = [
        "Budget!B2:B10#2,3",
        "Budget!C2:C10 E2#1",
        "Budget!D2:D10#4",
        "Budget!F1:F20#5,6",
        "Budget!G1:G5#7",
        "Budget!XFD1048576",
        "Other!A1:A5#1",
        "Other!XFD1048576",
    ];
    assert_eq!(targets(&cond_formats_suite(3), &cf_book(CF_X14)), want);
}

/// The conditional formatting suite, without a budget, on a sheet whose
/// blocks share and overlap ranges (cf_shared_book): the identity plan
/// sends every block back, and every block's variation reads back or is a
/// documented refusal: the two blocks sharing priority 9 at E5, and the
/// rules with more formulas than their operator takes.
#[test]
fn laws_cond_formats_shared() {
    let suite = cond_formats_suite(0);
    let want = [
        "Shared!D20#1",
        "Shared!D20#2",
        "Shared!D20#3",
        "Shared!A7:D7#4",
        "Shared!A7#5",
        "Shared!A2:D2#6,6",
        "Shared!B30#7,10",
        "Shared!B31#8",
        "Shared!E5#9",
        "Shared!E5#9#2",
        "Shared!XFD1048576",
    ];
    assert_eq!(targets(&suite, &cf_shared_book()), want);
    let rep = check_books(&suite, &[cf_shared_book()], 91);
    let counts = (rep.identity_plans, rep.inverse_ok, rep.inverse_refused);
    assert!(
        counts == (1, 7, 4) && rep.atomic_plans > 0 && rep.sequence_pairs > 0,
        "laws exercised: {rep:?}"
    );
}
