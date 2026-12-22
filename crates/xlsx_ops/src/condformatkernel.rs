use crate::*;
use ooxml_splice::Writer;
use ooxml_xmlscan::{self as xmlscan, Kind, Token};
use std::collections::HashMap;
use xlsx_sheet::{CFBlock, CFRule, SheetBox};

// The conditional formatting kernel: pure over the bytes of a sheet's
// conditionalFormatting elements (as edit.Sheet.Element gives them) and
// their sheet.ReadConditionalFormats blocks.

/// span is src[start..end] for offsets the xml scanner gave.
pub(crate) fn span(src: &str, start: i64, end: i64) -> &str {
    &src[start as usize..end as usize]
}

/// CondRuleElement returns r, a rule in its stored form (sheet.CFRule:
/// Type and Operator schema values, Formulas stored texts), as a
/// <cfRule> element in the sheet's element prefix p: its attributes in
/// CT_CfRule's order (type, dxfId, priority, stopIfTrue, aboveAverage,
/// percent, bottom, operator, text, rank, stdDev, equalAverage; booleans
/// written only when not their schema default, as "1", or "0" for
/// aboveAverage, as Excel writes them), then a formula child per
/// formula. Excel's forms: `<cfRule type="cellIs" dxfId="2" priority="3"
/// operator="greaterThan"><formula>2</formula></cfRule>` and
/// `<cfRule type="top10" dxfId="1" priority="1" bottom="1" rank="4"/>`
/// (open-xml-sdk basicspreadsheet.xlsx and FilterByCF.xlsx, written by
/// Excel).
pub fn cond_rule_element(p: &str, r: &CFRule) -> gostd::Result<String> {
    let mut w = Writer::default();
    write_cond_rule(&mut w, p, r);
    w.string()
}

/// writeCondRule writes r to w as CondRuleElement describes.
pub(crate) fn write_cond_rule(w: &mut Writer, p: &str, r: &CFRule) {
    w.start(&format!("{p}cfRule"));
    w.attr("type", &r.type_);
    if r.has_dxf {
        w.attr("dxfId", &r.dxf_id.to_string());
    }
    w.attr("priority", &r.priority.to_string());
    for (name, val, on) in [
        ("stopIfTrue", "1", r.stop_if_true),
        ("aboveAverage", "0", !r.above_average),
        ("percent", "1", r.percent),
        ("bottom", "1", r.bottom),
    ] {
        if on {
            w.attr(name, val);
        }
    }
    if !r.operator.is_empty() {
        w.attr("operator", &r.operator);
    }
    if !r.text.is_empty() {
        w.attr("text", &r.text);
    }
    if r.has_rank {
        w.attr("rank", &r.rank.to_string());
    }
    if r.has_std_dev {
        w.attr("stdDev", &r.std_dev.to_string());
    }
    if r.equal_average {
        w.attr("equalAverage", "1");
    }
    for f in &r.formulas {
        w.start(&format!("{p}formula"));
        w.text(f);
        w.end();
    }
    w.end();
}

/// CondRuleSource is one rule of the block CondBlockElement writes:
/// Kept, the stored bytes of a rule kept as it is, or else Rule, written
/// as CondRuleElement writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CondRuleSource {
    pub kept: String,
    pub rule: CFRule,
}

/// CondBlockElement returns a <conditionalFormatting> element holding
/// rules in order. When old (the xml it is in, its start tag and its end)
/// is the block it replaces at the same areas, the element keeps
/// that block's start and end tags, so its attributes and namespace
/// declarations stay as stored; when old is that block as an empty tag
/// (no rules, so none kept), a new element in its name copies its
/// attributes; else a new one in prefix p has sqref. A kept rule needs
/// an old start tag.
pub fn cond_block_element(
    p: &str,
    sqref: &str,
    rules: &[CondRuleSource],
    old: Option<(&str, Token, i64)>,
) -> gostd::Result<String> {
    let mut w = Writer::default();
    match old {
        Some((xml, tag, old_end)) if tag.kind == Kind::StartTag => {
            let (content_end, end) = xmlscan::element_end(span(xml, 0, old_end), tag)?;
            let mut b = span(xml, tag.start, tag.end).to_string();
            for r in rules {
                if r.kept.is_empty() {
                    b.push_str(&cond_rule_element(p, &r.rule)?);
                } else {
                    b.push_str(&r.kept);
                }
            }
            b.push_str(span(xml, content_end, end));
            return Ok(b);
        }
        Some((xml, tag, _)) if tag.kind == Kind::EmptyTag => {
            w.start(tag.name(xml));
            for a in xmlscan::attrs(xml, tag) {
                w.attr(a.name(xml), &a.value(xml));
            }
        }
        _ => {
            w.start(&format!("{p}conditionalFormatting"));
            w.attr("sqref", sqref);
        }
    }
    for r in rules {
        if !r.kept.is_empty() {
            gostd::bail!("conditional formatting: a kept rule without its block");
        }
        write_cond_rule(&mut w, p, &r.rule);
    }
    w.end();
    w.string()
}

/// SpliceCondFormats returns xml (the sheet's conditionalFormatting
/// elements, blocks their sheet.ReadConditionalFormats) with the blocks
/// at the indexes remove taken out and add ("" for none) put in where
/// the first removed one was, or after the last block when none is
/// removed. Every other block keeps its bytes; the result is "" when no
/// block is left.
pub fn splice_cond_formats(
    xml: &str,
    blocks: &[CFBlock],
    remove: &[i64],
    add: &str,
) -> gostd::Result<String> {
    if remove.is_empty() {
        return Ok(format!("{xml}{add}"));
    }
    let edit = |(k, &i): (usize, &i64)| {
        let b = &blocks[i as usize];
        xmlscan::Edit {
            start: b.start,
            end: b.end,
            text: if k == 0 { add.into() } else { String::new() },
        }
    };
    let mut edits: Vec<_> = remove.iter().enumerate().map(edit).collect();
    let out = xmlscan::apply(xml, &mut edits)?;
    if gostd::strings::trim_space(&out).is_empty() {
        return Ok(String::new());
    }
    Ok(out)
}

/// CondFormatsInside returns the indexes of the blocks that lie inside
/// at (each of a block's areas inside one of at's areas), in order. One
/// with a cell in at that does not lie inside it is a Rejection
/// (operation_failed at at, detail its range): the tool does not cut a
/// conditional format's range. A pivot table's block inside at is a
/// Rejection too (the pivot table names its rules), and with opaqueOK
/// false so is one holding markup the tool does not model. A block whose
/// sqref does not parse is left alone (a defect the input had).
pub fn cond_formats_inside(
    blocks: &[CFBlock],
    sheet_name: &str,
    at: &[SheetBox],
    opaque_ok: bool,
) -> gostd::Result<Vec<i64>> {
    let mut inside = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        if !b.areas_ok || !boxes_meet(&b.areas, at) {
            continue;
        }
        if !boxes_inside(&b.areas, at) {
            return Err(block_refusal(
                b,
                sheet_name,
                "the range cuts a conditional format: give a range that holds all of its cells, or none of them",
            ));
        }
        cond_block_replaceable(b, sheet_name, opaque_ok)?;
        inside.push(i as i64);
    }
    Ok(inside)
}

/// block_refusal is the operation_failed at at for block b.
fn block_refusal(b: &CFBlock, sheet_name: &str, msg: &str) -> gostd::Error {
    Rejection {
        detail: sqref_text(sheet_name, &b.areas),
        ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
    }
    .into()
}

/// CondBlockReplaceable returns nil when a set or delete may take out
/// block b: a pivot table's block is a Rejection (operation_failed at
/// at, detail its range; the pivot table names its rules), and with
/// opaqueOK false so is one holding markup the tool does not model.
pub fn cond_block_replaceable(b: &CFBlock, sheet_name: &str, opaque_ok: bool) -> gostd::Result<()> {
    if b.pivot {
        return Err(block_refusal(
            b,
            sheet_name,
            "a pivot table's conditional format is inside the range; the tool does not write it",
        ));
    }
    if b.opaque && !opaque_ok {
        let msg = "a conditional format inside the range holds markup the tool does not model; it can be deleted but not replaced";
        return Err(block_refusal(b, sheet_name, msg));
    }
    Ok(())
}

/// NamedCondBlocks returns, in order, the indexes of the blocks whose
/// areas are areas (in the same order, as read shows them) and one of
/// whose rules has one of the priorities given: the blocks an entry of
/// read's conditional_formats, sent back, names. Read shows each rule's
/// priority, so an entry sent back names the block it was read from
/// (and every block at the same areas that shares one of its
/// priorities).
pub fn named_cond_blocks(blocks: &[CFBlock], areas: &[SheetBox], given: &[i64]) -> Vec<i64> {
    let named = |b: &CFBlock| {
        b.areas_ok
            && b.areas == areas
            && b.rules
                .iter()
                .any(|r| r.has_priority && given.contains(&r.priority))
    };
    (0..)
        .zip(blocks)
        .filter(|(_, b)| named(b))
        .map(|(i, _)| i)
        .collect()
}

/// RulePriorities returns the priorities of the rules of blocks, those
/// of the blocks at the indexes skip left out, and extra after them.
pub fn rule_priorities(blocks: &[CFBlock], skip: &[i64], extra: &[i64]) -> Vec<i64> {
    let left = (0..).zip(blocks).filter(|(i, _)| !skip.contains(i));
    let own = left
        .flat_map(|(_, b)| &b.rules)
        .filter(|r| r.has_priority)
        .map(|r| r.priority);
    own.chain(extra.iter().copied()).collect()
}

/// AssignPriorities returns the priority of each rule of a new block:
/// given[i] when set (a priority the plan names, or the one a rule keeps
/// from the rule it replaces), else the next after the largest of all
/// (every priority the sheet has, and every given one). used are the
/// priorities rules left on the sheet hold. A priority given twice, or
/// one used holds, is a Rejection at rules[i].priority; so is a next
/// priority past the largest int (2,147,483,647). own[i] (own may be
/// empty) marks given[i] as the priority the replaced rule at the same
/// index already held: it is not checked against used, nor against the
/// other rules given it that are own too, since a duplicate the input
/// already had (LibreOffice writes blocks sharing priorities, ClosedXML
/// rules of one block sharing one) is not one the write introduces.
pub fn assign_priorities(
    given: &[Option<i64>],
    own: &[bool],
    all: &[i64],
    used: &[i64],
) -> gostd::Result<Vec<i64>> {
    let mut next = all
        .iter()
        .chain(given.iter().flatten())
        .copied()
        .fold(0, i64::max);
    let mut out = Vec::with_capacity(given.len());
    // seen maps each priority given so far to whether every rule that
    // took it keeps its replaced rule's (own).
    let mut seen: HashMap<i64, bool> = HashMap::new();
    for (i, g) in given.iter().enumerate() {
        let refused = |msg: String| {
            Err(refuse(
                cli::CODE_OPERATION_FAILED,
                &format!("rules[{i}].priority"),
                msg,
            )
            .into())
        };
        let p = match *g {
            Some(p) => p,
            None => {
                if next >= i64::from(i32::MAX) {
                    return refused(
                        "the sheet's largest priority leaves no room for a new rule; give priority"
                            .into(),
                    );
                }
                next += 1;
                next
            }
        };
        out.push(p);
        let mine = own.get(i).copied().unwrap_or(false);
        let before = seen.get(&p).copied();
        if before.is_some_and(|all_own| !(all_own && mine)) || (!mine && used.contains(&p)) {
            return refused(format!(
                "priority {p} is another rule's on the sheet; priorities are unique"
            ));
        }
        seen.insert(p, mine && before.unwrap_or(true));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given priorities stay, the others follow the largest of the sheet's
    /// and the given ones, and a priority given twice (unless every rule
    /// giving it keeps its replaced rule's) or held by a rule left on the
    /// sheet is refused at its rule.
    #[test]
    fn priorities_assigned() {
        type Case<'a> = (
            &'a [Option<i64>],
            &'a [bool],
            &'a [i64],
            &'a [i64],
            std::result::Result<&'a [i64], &'a str>,
        );
        let cases: &[Case] = &[
            (&[None, None], &[], &[3, 7, 2], &[3, 7], Ok(&[8, 9])),
            (&[Some(2), None], &[], &[2, 5], &[5], Ok(&[2, 6])),
            (&[None, Some(20)], &[], &[1], &[], Ok(&[21, 20])),
            (&[Some(5)], &[], &[5], &[5], Err("rules[0].priority")),
            (&[Some(5), None], &[true, false], &[5], &[5], Ok(&[5, 6])),
            // Rules of a block sharing a priority each keep it (ClosedXML
            // TemplateWithTableSourcePivotTables.xlsx).
            (&[Some(5), Some(5)], &[true, true], &[5], &[], Ok(&[5, 5])),
            (
                &[Some(5), Some(5)],
                &[true, false],
                &[5],
                &[],
                Err("rules[1].priority"),
            ),
            (
                &[Some(5), Some(5)],
                &[false, true],
                &[5],
                &[],
                Err("rules[1].priority"),
            ),
            (&[Some(4), Some(4)], &[], &[], &[], Err("rules[1].priority")),
            (&[None], &[], &[2147483647], &[], Err("rules[0].priority")),
        ];
        for (given, own, all, used, want) in cases {
            let got = assign_priorities(given, own, all, used)
                .map_err(|e| e.with_as(|r: &Rejection| r.field.clone()).unwrap());
            assert_eq!(
                got.as_deref(),
                want.map_err(String::from).as_ref().map(|w| *w),
                "{given:?} {own:?} {all:?} {used:?}"
            );
        }
    }

    /// The new block takes the first removed one's place, or goes after
    /// the last; the others keep their bytes; nothing left is "".
    #[test]
    fn blocks_spliced() {
        let block = |at: &str, n: i64| {
            format!(
                r#"<conditionalFormatting sqref="{at}"><cfRule type="uniqueValues" priority="{n}"/></conditionalFormatting>"#
            )
        };
        let (a, b, c) = (block("A1", 1), block("B1", 2), block("C1", 3));
        let xml = format!("{a}{b}{c}");
        let blocks = xlsx_sheet::read_conditional_formats(&xml).unwrap();
        for (remove, add, want) in [
            (&[][..], "<N/>", format!("{a}{b}{c}<N/>")),
            (&[1, 2], "<N/>", format!("{a}<N/>")),
            (&[0], "", format!("{b}{c}")),
            (&[0, 1, 2], "", String::new()),
        ] {
            assert_eq!(
                splice_cond_formats(&xml, &blocks, remove, add).unwrap(),
                want,
                "{remove:?}"
            );
        }
    }

    /// Attributes in CT_CfRule order, defaults left out, Excel's forms.
    #[test]
    fn rule_elements() {
        let on = CFRule {
            above_average: true,
            ..Default::default()
        };
        for (p, r, want) in [
            (
                "",
                CFRule {
                    type_: "cellIs".into(),
                    has_dxf: true,
                    dxf_id: 2,
                    priority: 3,
                    operator: "greaterThan".into(),
                    formulas: vec!["2".into()],
                    ..on.clone()
                },
                r#"<cfRule type="cellIs" dxfId="2" priority="3" operator="greaterThan"><formula>2</formula></cfRule>"#,
            ),
            (
                "",
                CFRule {
                    type_: "top10".into(),
                    has_dxf: true,
                    dxf_id: 1,
                    priority: 1,
                    bottom: true,
                    has_rank: true,
                    rank: 4,
                    ..on.clone()
                },
                r#"<cfRule type="top10" dxfId="1" priority="1" bottom="1" rank="4"/>"#,
            ),
            (
                "",
                CFRule {
                    type_: "aboveAverage".into(),
                    priority: 6,
                    stop_if_true: true,
                    has_std_dev: true,
                    std_dev: 1,
                    equal_average: true,
                    ..Default::default()
                },
                r#"<cfRule type="aboveAverage" priority="6" stopIfTrue="1" aboveAverage="0" stdDev="1" equalAverage="1"/>"#,
            ),
            (
                "x:",
                CFRule {
                    type_: "containsText".into(),
                    priority: 4,
                    operator: "containsText".into(),
                    text: r#"a"<b"#.into(),
                    formulas: vec![r#"NOT(ISERROR(SEARCH("a""<b",B3)))"#.into()],
                    ..on.clone()
                },
                r#"<x:cfRule type="containsText" priority="4" operator="containsText" text="a&quot;&lt;b"><x:formula>NOT(ISERROR(SEARCH("a""&lt;b",B3)))</x:formula></x:cfRule>"#,
            ),
        ] {
            assert_eq!(cond_rule_element(p, &r).unwrap(), want);
        }
    }

    /// A block replacing one at the same areas keeps its start and end
    /// tags around kept and new rules; an empty old block gives its
    /// attributes to a new element; a new block is in the sheet's prefix.
    #[test]
    fn block_elements() {
        let new = || CondRuleSource {
            rule: CFRule {
                type_: "uniqueValues".into(),
                priority: 7,
                above_average: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let kept = |s: &str| CondRuleSource {
            kept: s.into(),
            ..Default::default()
        };
        let xml = r#"<x:conditionalFormatting xmlns:q="urn:q" sqref="A1" q:k="v"><x:cfRule type="duplicateValues" priority="1"/></x:conditionalFormatting><conditionalFormatting sqref="B1" q:k="w"/>"#;
        let blocks = xlsx_sheet::read_conditional_formats(xml).unwrap();
        for (old, rules, want) in [
            (
                Some(0),
                vec![
                    kept(r#"<x:cfRule type="duplicateValues" priority="1"/>"#),
                    new(),
                ],
                r#"<x:conditionalFormatting xmlns:q="urn:q" sqref="A1" q:k="v"><x:cfRule type="duplicateValues" priority="1"/><x:cfRule type="uniqueValues" priority="7"/></x:conditionalFormatting>"#,
            ),
            (
                Some(1),
                vec![new()],
                r#"<conditionalFormatting sqref="B1" q:k="w"><x:cfRule type="uniqueValues" priority="7"/></conditionalFormatting>"#,
            ),
            (
                None,
                vec![new()],
                r#"<x:conditionalFormatting sqref="C1 D2"><x:cfRule type="uniqueValues" priority="7"/></x:conditionalFormatting>"#,
            ),
        ] {
            let old = old.map(|i: usize| (xml, blocks[i].tag, blocks[i].end));
            assert_eq!(
                cond_block_element("x:", "C1 D2", &rules, old).unwrap(),
                want
            );
        }
        assert!(
            cond_block_element("", "A1", &[kept("<cfRule/>")], None).is_err(),
            "a kept rule without its block"
        );
    }
}
