use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::fmt::q;
use gostd::strings;
use ooxml_xmlscan as xmlscan;
use std::collections::HashSet;
use xlsx_formula::{EditKind, FormulaCell};

/// ShiftSqref shifts an ST_Sqref value (space-separated cells and areas)
/// for e on its own sheet (chunk K8c): each area moves or grows as Shift
/// moves references; cells a delete removes leave the list; "" when none
/// remains.
pub fn shift_sqref(sqref: &str, e: &xlsx_formula::Edit) -> Result<String> {
    let own = xlsx_formula::Sheets {
        own: e.sheet.clone(),
        ..Default::default()
    };
    let mut out = Vec::new();
    for ref_ in strings::fields_seq(sqref) {
        let Some((_, bad)) = xlsx_formula::parse_ref_body(ref_) else {
            return Err(errorf!("invalid sqref {}", q(ref_)));
        };
        if bad {
            // #REF!, a defect the input already has: it names nothing
            // and is left as it is.
            out.push(ref_.to_string());
            continue;
        }
        // Whole rows and columns ("27:27", "C:E") shift as Shift moves
        // them.
        let shifted = xlsx_formula::shift(ref_, &own, e)?;
        if shifted != "#REF!" {
            out.push(shifted);
        }
    }
    Ok(out.join(" "))
}

/// ShiftConditionalFormatting rewrites one <conditionalFormatting>
/// element: its sqref (ShiftSqref) and every <formula> text of its rules
/// (reanchor, then formula.Shift with sh); "" when its sqref empties.
pub fn shift_conditional_formatting(
    xml: &str,
    sh: &xlsx_formula::Sheets,
    e: &xlsx_formula::Edit,
) -> Result<(String, Stats)> {
    rewrite_sq_xml(xml, e, false, true, &mut anchored(sh, e))
}

/// ShiftDataValidations rewrites a <dataValidations> element: each
/// dataValidation's sqref and formula1/formula2 texts (reanchored, then
/// shifted, as ShiftConditionalFormatting's); one whose sqref empties
/// goes; count kept right; "" when none remains.
pub fn shift_data_validations(
    xml: &str,
    sh: &xlsx_formula::Sheets,
    e: &xlsx_formula::Edit,
) -> Result<(String, Stats)> {
    rewrite_sq_xml(xml, e, true, true, &mut anchored(sh, e))
}

/// frame is one open element while rewriting an sqref element.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Frame {
    pub(crate) tag: ooxml_xmlscan::Token,
    pub(crate) remove: bool,
}

/// anchor is what a block (a conditionalFormatting element, or one
/// dataValidation) needs to rewrite its formulas: the distance from its
/// top-left cell before the edit to the cell that is its top-left after
/// it, where that cell was before the edit (reanchor), and its first area
/// after the edit, which names it in a ref-error hazard.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Anchor {
    pub(crate) from: xlsx_formula::FormulaCell,
    pub(crate) to: xlsx_formula::FormulaCell,
    pub(crate) first: String,
}

/// reanchor returns the anchor of a block whose sqref is old before e
/// and shifted after it. Its formulas are relative to the top-left cell
/// of its areas (sheet.TopLeft), as cell formulas are to their cell.
/// When a delete removes that cell's row (column), the cell that becomes
/// the top-left is one the block had further down (right), in another
/// column (row) too when the areas differ in it: to keep the
/// formula of every remaining cell, the formulas are first written for
/// that cell's position before the edit (formula.Translate from the old
/// top-left to it), and only then shifted, as Excel re-anchors them. An
/// insert never moves the top-left away from its cell: from is to. A
/// sqref that does not parse as areas (one with #REF!) keeps its anchor.
pub(crate) fn reanchor(old: &str, shifted: &str, e: &xlsx_formula::Edit) -> Anchor {
    let mut a = Anchor {
        first: first_field(shifted),
        ..Default::default()
    };
    let (Some(before), Some(after)) = (
        xlsx_sheet::sqref_boxes(old),
        xlsx_sheet::sqref_boxes(shifted),
    ) else {
        return a;
    };
    if before.is_empty() || after.is_empty() {
        return a;
    }
    let (r, c) = xlsx_sheet::top_left(&before);
    a.from = FormulaCell {
        row: r,
        col: c,
        ..Default::default()
    };
    let (mut r2, mut c2) = xlsx_sheet::top_left(&after);
    a.to = match e.kind {
        EditKind::DeleteRows => {
            if r2 >= e.at {
                r2 += e.count;
            }
            FormulaCell {
                row: r2,
                col: c2,
                ..Default::default()
            }
        }
        EditKind::DeleteCols => {
            if c2 >= e.at {
                c2 += e.count;
            }
            FormulaCell {
                row: r2,
                col: c2,
                ..Default::default()
            }
        }
        _ => a.from,
    };
    a
}

/// firstField is the first area of an sqref value ("" when it has none).
pub(crate) fn first_field(sqref: &str) -> String {
    strings::fields_seq(sqref)
        .next()
        .unwrap_or_default()
        .to_string()
}

/// shiftAnchored rewrites one formula text of a block with anchor a for
/// e: written for the block's new top-left (formula.Translate from a.from
/// to a.to; when that would push a reference off the grid, the text as
/// it is) and then shifted (formula.Shift with sh).
pub(crate) fn shift_anchored(
    text: &str,
    a: &Anchor,
    sh: &xlsx_formula::Sheets,
    e: &xlsx_formula::Edit,
) -> Result<String> {
    if a.from != a.to
        && let Ok(moved) = xlsx_formula::translate(text, a.from, a.to)
    {
        return xlsx_formula::shift(&moved, sh, e);
    }
    xlsx_formula::shift(text, sh, e)
}

/// anchored is shiftAnchored for sh and e, as rewriteSqXML takes it.
pub(crate) fn anchored<'a>(
    sh: &'a xlsx_formula::Sheets,
    e: &'a xlsx_formula::Edit,
) -> impl FnMut(&str, &Anchor) -> Result<String> + 'a {
    move |text, a| {
        shift_anchored(text, a, sh, e).or_else(|err| {
            let mut u = Unlexed {
                target: xlsx_model::sheet_id(&sh.own),
                where_: format!("a conditional format or data validation on {}", sh.own),
                ..Default::default()
            };
            unlexed(Some(&err), &mut u, text)?;
            Err(err)
        })
    }
}

/// rewriteSqXML rewrites one <conditionalFormatting> element (dv false)
/// or one <dataValidations> element (dv true) of src for e: the root
/// sqref (conditional formatting) or each dataValidation's sqref, and
/// every formula text of a rule that stays (shiftAnchored), with the
/// count kept right. A formula that gains a #REF! adds the block's first
/// area after the edit to Stats.RefErrors, once per block.
///
/// own is whether the element is on the edited sheet. On another sheet
/// (own false) no cell moves: the sqrefs stay (e is not used), every
/// block keeps its anchor, and only the formula texts are rewritten.
/// rewrite is the formula rewrite, given the block's anchor (anchored
/// for a shift).
pub(crate) fn rewrite_sq_xml(
    src: &str,
    e: &xlsx_formula::Edit,
    dv: bool,
    own: bool,
    rewrite: &mut dyn FnMut(&str, &Anchor) -> Result<String>,
) -> Result<(String, Stats)> {
    let local = if dv {
        "dataValidations"
    } else {
        "conditionalFormatting"
    };
    let mut patches = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    let mut root: Option<xmlscan::Token> = None;
    let mut removed = Vec::new();
    // anchors are the blocks' anchors: the root's (conditional
    // formatting, index 0) or each dataValidation's, by rule index.
    let mut anchors = Vec::new();
    let mut kept = 0i64;
    let mut pos = 0;
    while pos < src.len() as i64 {
        let t = xmlscan::next(src, pos)?;
        pos = t.end;
        if !t.is_element() && t.kind != xmlscan::Kind::EndTag {
            continue;
        }
        let name = t.local(src);
        if t.kind == xmlscan::Kind::EndTag {
            let f = match stack.pop() {
                Some(f) if f.tag.local(src) == name => f,
                _ => return Err(errorf!("mismatched XML tag")),
            };
            if f.remove && !stack.last().is_some_and(|p| p.remove) {
                patches.push(xmlscan::Edit {
                    start: f.tag.start,
                    end: t.end,
                    text: String::new(),
                });
            }
            continue;
        }
        if stack.last().is_some_and(|p| p.remove) {
            if t.kind != xmlscan::Kind::EmptyTag {
                stack.push(Frame {
                    tag: t,
                    remove: true,
                });
            }
            continue;
        }
        let is_root = stack.is_empty();
        if is_root {
            if root.is_some() {
                return Err(errorf!("multiple XML roots"));
            }
            root = Some(t);
            if name != local {
                return Err(errorf!("unexpected XML root"));
            }
        }
        let rule = dv && stack.len() == 1 && name == "dataValidation";
        if rule {
            removed.push(false);
        }
        let mut remove = false;
        if rule || !dv && is_root {
            let Some(a) = xmlscan::find_attr(src, t, "sqref") else {
                return Err(errorf!("missing sqref"));
            };
            let val = xmlscan::decode_attr(a.raw(src));
            if !own {
                kept += 1;
                anchors.push(Anchor {
                    first: first_field(&val),
                    ..Default::default()
                });
            } else {
                let shifted = shift_sqref(&val, e)?;
                if shifted.is_empty() {
                    anchors.push(Anchor::default());
                    remove = true;
                    if let (true, Some(last)) = (rule, removed.last_mut()) {
                        *last = true;
                    }
                } else {
                    kept += 1;
                    anchors.push(reanchor(&val, &shifted, e));
                    if shifted != val {
                        let text = xmlscan::escape_attr(&shifted, a.quote(src)).into_owned();
                        patches.push(xmlscan::Edit {
                            start: a.value_start,
                            end: a.value_end,
                            text,
                        });
                    }
                }
            }
        }
        if t.kind == xmlscan::Kind::EmptyTag {
            if remove {
                patches.push(xmlscan::Edit {
                    start: t.start,
                    end: t.end,
                    text: String::new(),
                });
            }
            continue;
        }
        stack.push(Frame { tag: t, remove });
    }
    let root = match root {
        Some(root) if stack.is_empty() => root,
        _ => return Err(errorf!("incomplete XML")),
    };
    if kept == 0 {
        return Ok(Default::default());
    }
    let mut adjusted = 0i64;
    let mut ref_errors = Vec::new();
    let mut reported = HashSet::new();
    let none = Anchor::default();
    xlsx_sheet::formula_texts(local, src, &mut |rule, start, end, text| {
        if rule >= 0 && removed.get(rule as usize) == Some(&true) {
            return Ok(());
        }
        let block = if dv { rule } else { 0 };
        let a = usize::try_from(block)
            .ok()
            .and_then(|i| anchors.get(i))
            .unwrap_or(&none);
        let shifted = rewrite(text, a)?;
        if shifted != text {
            patches.push(xmlscan::Edit {
                start,
                end,
                text: xlsx_sheet::escape_formula(src, start, &shifted),
            });
            adjusted += 1;
        }
        if strings::count(&shifted, "#REF!") > strings::count(text, "#REF!")
            && !a.first.is_empty()
            && reported.insert(block)
        {
            ref_errors.push(a.first.clone());
        }
        Ok(())
    })?;
    let count = kept.to_string();
    if dv && xmlscan::find_attr(src, root, "count").is_some_and(|a| a.raw(src) != count) {
        let tag = xmlscan::edit_tag(
            src,
            root,
            &[xmlscan::AttrEdit {
                name: "count".into(),
                value: count,
                ..Default::default()
            }],
        )?;
        patches.push(xmlscan::Edit {
            start: root.start,
            end: root.end,
            text: tag,
        });
    }
    let out = xmlscan::apply(src, &mut patches)?;
    Ok((
        out,
        Stats {
            adjusted: adjusted.into(),
            ref_errors: ref_errors.into(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use EditKind::*;

    fn edit(kind: EditKind, at: i64, count: i64) -> xlsx_formula::Edit {
        xlsx_formula::Edit {
            sheet: "S".into(),
            kind,
            at,
            count,
        }
    }

    fn sheets() -> xlsx_formula::Sheets {
        xlsx_formula::Sheets {
            own: "S".into(),
            order: vec!["S".into(), "Other".into()],
        }
    }

    fn cf(sqref: &str, f: &str) -> String {
        format!(
            r#"<conditionalFormatting sqref="{sqref}"><cfRule type="expression" priority="1"><formula>{f}</formula></cfRule></conditionalFormatting>"#
        )
    }

    fn dv(rules: &[(&str, &str)]) -> String {
        let rules: Vec<String> = rules
            .iter()
            .map(|(sqref, f)| format!(r#"<dataValidation type="whole" sqref="{sqref}"><formula1>{f}</formula1></dataValidation>"#))
            .collect();
        format!(
            r#"<dataValidations count="{}">{}</dataValidations>"#,
            rules.len(),
            rules.concat()
        )
    }

    // Formulas are relative to their block's top-left cell: when a delete
    // removes that cell, each remaining cell keeps referring to what it
    // referred to.
    #[test]
    fn reanchors() {
        for (name, xml, e, want, ref_error) in [
            (
                "cf delete first row",
                cf("A1:A3", "A1&gt;2"),
                edit(DeleteRows, 1, 1),
                cf("A1:A2", "A1&gt;2"),
                "",
            ),
            (
                "cf delete first two rows",
                cf("A1:A5", "A1&gt;2"),
                edit(DeleteRows, 1, 2),
                cf("A1:A3", "A1&gt;2"),
                "",
            ),
            (
                "cf delete a middle row",
                cf("A1:A5", "A1&gt;2"),
                edit(DeleteRows, 3, 1),
                cf("A1:A4", "A1&gt;2"),
                "",
            ),
            (
                "cf delete first column",
                cf("A1:C1", "A1&gt;0"),
                edit(DeleteCols, 1, 1),
                cf("A1:B1", "A1&gt;0"),
                "",
            ),
            (
                "cf delete first rows, other sheet",
                cf("A1:A3", "Other!A1&gt;0"),
                edit(DeleteRows, 1, 1),
                cf("A1:A2", "Other!A2&gt;0"),
                "",
            ),
            (
                "cf absolute into the deleted row",
                cf("A1:A3", "$A$1&gt;0"),
                edit(DeleteRows, 1, 1),
                cf("A1:A2", "#REF!&gt;0"),
                "A1:A2",
            ),
            (
                "cf relative into the deleted row",
                cf("A2:A4", "A1&gt;0"),
                edit(DeleteRows, 2, 1),
                cf("A2:A3", "#REF!&gt;0"),
                "A2:A3",
            ),
            (
                "cf insert rows above",
                cf("A1:A3", "A1&gt;2"),
                edit(InsertRows, 1, 2),
                cf("A3:A5", "A3&gt;2"),
                "",
            ),
            (
                "cf insert a column inside",
                cf("A1:C1", "B1&gt;0"),
                edit(InsertCols, 2, 1),
                cf("A1:D1", "C1&gt;0"),
                "",
            ),
            (
                "cf insert a column before",
                cf("B1:C1", "B1&gt;0"),
                edit(InsertCols, 1, 1),
                cf("C1:D1", "C1&gt;0"),
                "",
            ),
            (
                "dv delete first row",
                dv(&[("B1:B3", "A1")]),
                edit(DeleteRows, 1, 1),
                dv(&[("B1:B2", "A1")]),
                "",
            ),
            (
                "dv delete first column",
                dv(&[("B1:D1", "B2")]),
                edit(DeleteCols, 2, 1),
                dv(&[("B1:C1", "B2")]),
                "",
            ),
            (
                "dv two areas",
                dv(&[("B1:B2 D1:D2", "A1")]),
                edit(DeleteRows, 1, 1),
                dv(&[("B1:B1 D1:D1", "A1")]),
                "",
            ),
            (
                "dv each block its own anchor",
                dv(&[("B1:B3", "A1"), ("C5", "A5")]),
                edit(DeleteRows, 1, 1),
                dv(&[("B1:B2", "A1"), ("C4", "A4")]),
                "",
            ),
            (
                "dv insert rows inside",
                dv(&[("B1:B3", "A1")]),
                edit(InsertRows, 2, 1),
                dv(&[("B1:B4", "A1")]),
                "",
            ),
        ] {
            let shift = if xml.starts_with("<c") {
                shift_conditional_formatting
            } else {
                shift_data_validations
            };
            let (got, stats) =
                shift(&xml, &sheets(), &e).unwrap_or_else(|err| panic!("{name}: {err}"));
            assert_eq!(got, want, "{name}");
            assert_eq!(stats.ref_errors.take().join(","), ref_error, "{name}");
        }
    }

    #[test]
    fn sqrefs() {
        let (del, ins) = (edit(DeleteRows, 3, 1), edit(InsertRows, 2, 1));
        for (sqref, e, want) in [
            ("A1 A3 B2:B4", &del, "A1 B2:B3"),
            ("A3", &del, ""),
            ("A1:A9", &edit(InsertRows, 5, 1), "A1:A10"),
            ("C1", &edit(DeleteCols, 3, 1), ""),
            ("27:27", &ins, "28:28"),
            ("1:5", &ins, "1:6"),
            ("C:E A1", &ins, "C:E A1"),
            ("#REF! B3", &ins, "#REF! B4"),
        ] {
            assert_eq!(shift_sqref(sqref, e).unwrap(), want, "{sqref}");
        }
        assert_eq!(
            shift_sqref("not-a-ref", &del).unwrap_err().to_string(),
            r#"invalid sqref "not-a-ref""#
        );
    }

    // A rule that goes is not read, even when its formula holds markup.
    #[test]
    fn removed_rule() {
        let e = edit(DeleteRows, 3, 1);
        let xml = r#"<dataValidations count="2"><dataValidation sqref="A3"><formula1><nested/></formula1></dataValidation><dataValidation sqref="B5"><formula1>A4&gt;0</formula1></dataValidation></dataValidations>"#;
        let want = r#"<dataValidations count="1"><dataValidation sqref="B4"><formula1>A3&gt;0</formula1></dataValidation></dataValidations>"#;
        let (got, stats) = shift_data_validations(xml, &sheets(), &e).unwrap();
        assert_eq!((got.as_str(), stats.adjusted.get()), (want, 1));
    }

    // A block of areas in different rows and columns keeps the formula of
    // its remaining cells when a delete removes the area that held its
    // top-left cell.
    #[test]
    fn reanchors_across_areas() {
        for (kind, want) in [
            (DeleteRows, cf("C4:C9", "C4&gt;0")),
            (DeleteCols, cf("B5:B10", "B5&gt;0")),
        ] {
            let src = cf("A1 C5:C10", "A1&gt;0");
            let (got, _) =
                shift_conditional_formatting(&src, &sheets(), &edit(kind, 1, 1)).unwrap();
            assert_eq!(got, want, "{kind:?}");
        }
    }
}
