use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::fmt::q;
use gostd::strings;
use ooxml_xmlscan as xmlscan;
use std::sync::LazyLock;
use xlsx_formula::{EditKind, RangeKind};

/// Element rewrites one top-level element of the edited sheet other than
/// sheetData (local its local name, xml its bytes as Sheet.Pieces gives
/// them) for e on that sheet (chunk K8a: the table and the simple
/// references; cols is ShiftCols, cols.go, K8b; conditional formatting and
/// data validation are ShiftConditionalFormatting and
/// ShiftDataValidations, sqref.go, K8c). The classification is a closed
/// table in this file (elementRules), one test per entry, and an element
/// the table does not list is refused when e could affect it and kept
/// otherwise:
///
///   - rewritten: dimension@ref; cols (min/max runs shifted on column
///     edits, split or shortened on deletes, unchanged on row edits);
///     mergeCells (refs shifted; a merge a delete removes or cuts to one
///     cell goes, while one the input stored as one cell is moved and
///     kept, R4; an emptied mergeCells is removed, R7; count kept
///     right); conditionalFormatting (sqref shifted, cells removed from
///     it; cfRule/formula texts shifted; an emptied one removed);
///     dataValidations (sqref and formula1/formula2 as above; count);
///     hyperlinks (hyperlink@ref; one a delete removes goes; the
///     relationship it names is left, unused: the next save by Excel
///     drops it); autoFilter (ShiftAutoFilter: its ref, filterColumn
///     colIds and sortState) and sortState (ShiftSortState),
///     autofilter.go; sheetViews (selection@activeCell and @sqref; one
///     a delete removes whole, or an insert would push past the grid,
///     stays at its address, as does a dimension a delete removes); rowBreaks and colBreaks (brk@id; count,
///     manualBreakCount). A view's topLeftCell, the sheetView's and a
///     pane's in any state (frozen, frozenSplit, split or none), is a
///     scroll position, not a reference (ECMA-376 Part 1 §18.3.1.66),
///     and stays (ruling C11).
///   - refused when affected (*Refused): extLst children with x14
///     references at or after the point (on the edited sheet; another
///     sheet's are rewritten, OtherExtLst); drawing and legacyDrawing are
///     checked by Guard, not here (their anchors live in other parts).
///   - kept as they are: sheetPr, sheetFormatPr, sheetCalcPr,
///     sheetProtection, protectedRanges (refused when affected),
///     printOptions, pageMargins, pageSetup, headerFooter, tableParts
///     (tables are Tables'), and the rest of the table.
///
/// The output is "" when the element is removed.
pub fn element(
    local: &str,
    xml: &str,
    sh: &xlsx_formula::Sheets,
    e: &xlsx_formula::Edit,
) -> Result<(String, Stats)> {
    xlsx_formula::shift(
        "",
        &xlsx_formula::Sheets {
            own: e.sheet.clone(),
            ..Default::default()
        },
        e,
    )?;
    let Some(&rule) = ELEMENT_RULES.get(local) else {
        return Err(Refused {
            construct: format!("unknown worksheet element {local}"),
            ..Refused::default()
        }
        .into());
    };
    let out = match rule {
        "keep" => xml.to_string(),
        "cols" => shift_cols(xml, e)?,
        "cf" => return shift_conditional_formatting(xml, sh, e),
        "dv" => return shift_data_validations(xml, sh, e),
        "filter" => shift_auto_filter(xml, e)?,
        "sort" => shift_sort_state(xml, e)?,
        _ => element_simple(local, xml, e, rule)?,
    };
    Ok((out, Stats::default()))
}

/// Each worksheet child is explicitly classified; sheetData has its own kernel.
pub(crate) static ELEMENT_RULES: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("autoFilter", "filter"),
            ("cellWatches", "keep"),
            ("colBreaks", "breaks"),
            ("cols", "cols"),
            ("conditionalFormatting", "cf"),
            ("controls", "keep"),
            ("customProperties", "keep"),
            ("customSheetViews", "keep"),
            ("dataConsolidate", "keep"),
            ("dataValidations", "dv"),
            ("dimension", "refs"),
            ("drawing", "keep"),
            ("drawingHF", "keep"),
            ("extLst", "guard"),
            ("headerFooter", "keep"),
            ("hyperlinks", "refs"),
            ("ignoredErrors", "keep"),
            ("legacyDrawing", "keep"),
            ("legacyDrawingHF", "keep"),
            ("mergeCells", "refs"),
            ("oleObjects", "keep"),
            ("pageMargins", "keep"),
            ("pageSetup", "keep"),
            ("phoneticPr", "keep"),
            ("picture", "keep"),
            ("printOptions", "keep"),
            ("protectedRanges", "guard"),
            ("rowBreaks", "breaks"),
            ("scenarios", "keep"),
            ("sheetCalcPr", "keep"),
            ("sheetFormatPr", "keep"),
            ("sheetPr", "keep"),
            ("sheetProtection", "keep"),
            ("sheetViews", "refs"),
            ("smartTags", "keep"),
            ("sortState", "sort"),
            ("tableParts", "keep"),
            ("webPublishItems", "keep"),
        ])
    });

/// elementFrame is one open element while rewriting a simple element.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ElementFrame {
    pub(crate) tag: ooxml_xmlscan::Token,
    pub(crate) remove: bool,
}

/// elementSimple rewrites one simple element of src (a refs, guard or
/// breaks element of Element's table) for e.
pub(crate) fn element_simple(
    local: &str,
    src: &str,
    e: &xlsx_formula::Edit,
    rule: &str,
) -> Result<String> {
    let mut patches = Vec::new();
    let mut stack: Vec<ElementFrame> = Vec::new();
    let mut root = xmlscan::Token::default();
    let (mut seen, mut kept, mut manual) = (false, 0i64, 0i64);
    let rows = matches!(e.kind, EditKind::InsertRows | EditKind::DeleteRows);
    let delete = matches!(e.kind, EditKind::DeleteRows | EditKind::DeleteCols);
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
                _ => return Err(errorf!("mismatched element tag")),
            };
            if f.remove {
                patches.push(xmlscan::Edit {
                    start: f.tag.start,
                    end: t.end,
                    text: String::new(),
                });
            }
            if rule == "guard" && name == "sqref" {
                let value = xmlscan::decode_attr(strings::trim_space(
                    &src[f.tag.end as usize..t.start as usize],
                ));
                element_guard(&value, e)?;
            }
            continue;
        }
        if stack.is_empty() {
            if seen || name != local {
                return Err(errorf!("unexpected element root"));
            }
            seen = true;
            root = t;
        }
        let mut remove = false;
        if rule == "guard" {
            for attr_name in ["sqref", "ref"] {
                let Some(a) = xmlscan::find_attr(src, t, attr_name) else {
                    if name == "protectedRange" && attr_name == "sqref" {
                        return Err(errorf!("missing protected range sqref"));
                    }
                    continue;
                };
                element_guard(&xmlscan::decode_attr(a.raw(src)), e)?;
            }
        }
        if rule == "refs" {
            let item = matches!(
                (local, name),
                ("mergeCells", "mergeCell") | ("hyperlinks", "hyperlink")
            );
            let attrs: &[&str] = match (local, name) {
                ("dimension", "dimension") => &["ref"],
                _ if item => &["ref"],
                ("sheetViews", "selection") => &["activeCell", "sqref"],
                _ => &[],
            };
            let before = patches.len();
            for attr_name in attrs {
                let Some(a) = xmlscan::find_attr(src, t, attr_name) else {
                    continue;
                };
                let value = xmlscan::decode_attr(a.raw(src));
                let shifted = match shift_sqref(&value, e) {
                    Err(err)
                        if local == "sheetViews"
                            && err.find::<xlsx_formula::Refusal>().is_some() =>
                    {
                        // A selection the edit would push past the grid
                        // stays whole at its address.
                        patches.truncate(before);
                        break;
                    }
                    shifted => shifted?,
                };
                if shifted.is_empty() {
                    if item {
                        remove = true;
                        break;
                    }
                    // A delete removed every cell the selection or
                    // dimension names: it stays at its address, as
                    // Excel leaves a selection (the cells there are
                    // now the ones after the delete); the dimension is
                    // a hint that never shrinks (V: refusing here
                    // refused a column delete on 105 corpus files).
                    continue;
                }
                if local == "mergeCells" {
                    if !matches!(xlsx_formula::parse_ref_body(&shifted), Some((_, false))) {
                        return Err(errorf!("invalid merge ref"));
                    }
                    if shifted != value && delete && one_cell(&shifted) && !one_cell(&value) {
                        // The delete cut the merge down to one cell. A
                        // merge the input stored as one cell is kept and
                        // moved (R4: read shows it).
                        remove = true;
                        break;
                    }
                }
                if shifted != value {
                    let text = xmlscan::escape_attr(&shifted, a.quote(src)).into_owned();
                    patches.push(xmlscan::Edit {
                        start: a.value_start,
                        end: a.value_end,
                        text,
                    });
                }
            }
            if item && !remove {
                kept += 1;
            }
        }
        if rule == "breaks" && name == "brk" {
            let Some(a) = xmlscan::find_attr(src, t, "id") else {
                return Err(errorf!("missing break id"));
            };
            let mut n = match gostd::strconv::atoi(a.raw(src)) {
                Ok(n) if n >= 0 => n,
                _ => return Err(errorf!("invalid break id")),
            };
            if (local == "rowBreaks") == rows {
                let lim = if rows {
                    xlsx_formula::MAX_ROWS
                } else {
                    xlsx_formula::MAX_COLS
                };
                if delete {
                    if n >= e.at + e.count {
                        n -= e.count;
                    } else if n >= e.at {
                        remove = true;
                    }
                } else if n >= e.at && n <= lim {
                    n += e.count;
                }
                if n > lim {
                    return Err(Refused {
                        construct: "page break outside grid".into(),
                        ..Refused::default()
                    }
                    .into());
                }
                let id = n.to_string();
                if !remove && id != a.raw(src) {
                    patches.push(xmlscan::Edit {
                        start: a.value_start,
                        end: a.value_end,
                        text: id,
                    });
                }
            }
            if !remove {
                kept += 1;
                if xmlscan::find_attr(src, t, "man")
                    .is_some_and(|a| matches!(a.raw(src), "1" | "true"))
                {
                    manual += 1;
                }
            }
        }
        if t.kind != xmlscan::Kind::EmptyTag {
            stack.push(ElementFrame { tag: t, remove });
        } else if remove {
            patches.push(xmlscan::Edit {
                start: t.start,
                end: t.end,
                text: String::new(),
            });
        }
    }
    if !seen || !stack.is_empty() {
        return Err(errorf!("incomplete element XML"));
    }
    let breaks = rule == "breaks";
    if (matches!(local, "mergeCells" | "hyperlinks") || breaks) && kept == 0 {
        return Ok(String::new());
    }
    if local == "mergeCells" || breaks {
        let counts = [("count", kept), ("manualBreakCount", manual)];
        let mut edits = Vec::new();
        for (name, n) in &counts[..if breaks { 2 } else { 1 }] {
            let value = n.to_string();
            if xmlscan::find_attr(src, root, name).is_some_and(|a| a.raw(src) != value) {
                edits.push(xmlscan::AttrEdit {
                    name: name.to_string(),
                    value,
                    ..Default::default()
                });
            }
        }
        if !edits.is_empty() {
            let tag = xmlscan::edit_tag(src, root, &edits)?;
            patches.push(xmlscan::Edit {
                start: root.start,
                end: root.end,
                text: tag,
            });
        }
    }
    xmlscan::apply(src, &mut patches)
}

/// elementGuard reports whether a guarded reference value would be
/// affected by e.
pub(crate) fn element_guard(value: &str, e: &xlsx_formula::Edit) -> Result<()> {
    let rows = matches!(e.kind, EditKind::InsertRows | EditKind::DeleteRows);
    for s in strings::fields_seq(value) {
        let Some((r, false)) = xlsx_formula::parse_ref_body(s) else {
            return Err(errorf!("invalid guarded reference {}", q(s)));
        };
        let hit = if rows {
            r.kind == RangeKind::Cols || r.from.row.max(r.to.row) >= e.at
        } else {
            r.kind == RangeKind::Rows || r.from.col.max(r.to.col) >= e.at
        };
        if hit {
            return Err(Refused {
                construct: "protected or extension reference".into(),
                ..Refused::default()
            }
            .into());
        }
    }
    Ok(())
}

/// oneCell reports whether ref, a merge's A1 reference, names one cell
/// (A6, or A6:A6); false when it does not parse.
pub(crate) fn one_cell(ref_: &str) -> bool {
    let Some((r, false)) = xlsx_formula::parse_ref_body(ref_) else {
        return false;
    };
    let (r1, c1, r2, c2) = r.bounds();
    r1 == r2 && c1 == c2
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use EditKind::*;
    use xlsx_formula::Edit;

    pub(crate) fn own() -> xlsx_formula::Sheets {
        xlsx_formula::Sheets {
            own: "Budget".into(),
            order: vec!["Budget".into(), "Other".into()],
        }
    }

    pub(crate) fn edit(kind: EditKind, at: i64, count: i64) -> Edit {
        Edit {
            sheet: "Budget".into(),
            kind,
            at,
            count,
        }
    }

    pub(crate) fn is_refused<T>(r: Result<T>) -> bool {
        r.is_err_and(|err| err.find::<Refused>().is_some())
    }

    fn check(name: &str, local: &str, xml: &str, want: &str, e: &Edit) {
        match element(local, xml, &own(), e) {
            Ok((got, _)) => assert_eq!(got, want, "{name} ({local})"),
            Err(err) => panic!("{name} ({local}): {err}"),
        }
    }

    // An element away from the edit is returned as it is, whatever its rule.
    #[test]
    fn every_rule_keeps_an_unaffected_element() {
        let e = edit(InsertRows, 5, 1);
        for (&name, &rule) in ELEMENT_RULES.iter() {
            let input = match (rule, name) {
                ("cols", _) => r#"<cols><col min="1" max="1"/></cols>"#.to_string(),
                ("cf", _) => r#"<conditionalFormatting sqref="A1"/>"#.to_string(),
                ("dv", _) => {
                    r#"<dataValidations><dataValidation sqref="A1"/></dataValidations>"#.to_string()
                }
                (_, "mergeCells") => {
                    r#"<mergeCells><mergeCell ref="A1:B1"/></mergeCells>"#.to_string()
                }
                (_, "hyperlinks") => {
                    r#"<hyperlinks><hyperlink ref="A1"/></hyperlinks>"#.to_string()
                }
                ("breaks", _) => format!(r#"<{name}><brk id="1"/></{name}>"#),
                _ => format!("<{name}/>"),
            };
            check("identity", name, &input, &input, &e);
        }
        assert!(is_refused(element("future", "<future/>", &own(), &e)));
    }

    #[test]
    fn elements_rewritten() {
        let (ins, del) = (edit(InsertRows, 2, 1), edit(DeleteRows, 2, 1));
        for (local, xml, want, e) in [
            (
                "dimension",
                r#"<dimension ref="A1:C5"/>"#,
                r#"<dimension ref="A1:C6"/>"#,
                &ins,
            ),
            (
                "mergeCells",
                r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="A2:B2"/></mergeCells>"#,
                r#"<mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#,
                &del,
            ),
            (
                "mergeCells",
                r#"<mergeCells count="1"><mergeCell ref="A2:B2"/></mergeCells>"#,
                "",
                &del,
            ),
            (
                "conditionalFormatting",
                r#"<conditionalFormatting sqref="A1:A5"><cfRule type="expression" priority="1"><formula>A3&gt;0</formula></cfRule></conditionalFormatting>"#,
                r#"<conditionalFormatting sqref="A1:A6"><cfRule type="expression" priority="1"><formula>A4&gt;0</formula></cfRule></conditionalFormatting>"#,
                &ins,
            ),
            (
                "dataValidations",
                r#"<dataValidations count="1"><dataValidation sqref="B3"><formula1>$A$1:$A$9</formula1></dataValidation></dataValidations>"#,
                r#"<dataValidations count="1"><dataValidation sqref="B4"><formula1>$A$1:$A$10</formula1></dataValidation></dataValidations>"#,
                &ins,
            ),
            (
                "hyperlinks",
                r#"<hyperlinks><hyperlink ref="A3" r:id="rId1"/></hyperlinks>"#,
                r#"<hyperlinks><hyperlink ref="A4" r:id="rId1"/></hyperlinks>"#,
                &ins,
            ),
            (
                "autoFilter",
                r#"<autoFilter ref="A1:C9"/>"#,
                r#"<autoFilter ref="A1:C8"/>"#,
                &del,
            ),
            (
                "sheetViews",
                r#"<sheetViews><sheetView workbookViewId="0"><selection activeCell="B3" sqref="B3"/></sheetView></sheetViews>"#,
                r#"<sheetViews><sheetView workbookViewId="0"><selection activeCell="B4" sqref="B4"/></sheetView></sheetViews>"#,
                &ins,
            ),
            (
                "rowBreaks",
                r#"<rowBreaks count="1" manualBreakCount="1"><brk id="5" max="16383" man="1"/></rowBreaks>"#,
                r#"<rowBreaks count="1" manualBreakCount="1"><brk id="6" max="16383" man="1"/></rowBreaks>"#,
                &ins,
            ),
            (
                "pageMargins",
                r#"<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>"#,
                r#"<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>"#,
                &ins,
            ),
            (
                "mergeCells",
                r#"<mergeCells count="2"><mergeCell ref="A1:A2"/><mergeCell ref="C3:D3"/></mergeCells>"#,
                r#"<mergeCells count="1"><mergeCell ref="C2:D2"/></mergeCells>"#,
                &del,
            ),
            (
                "hyperlinks",
                r#"<hyperlinks><hyperlink ref="A2"/><hyperlink ref="B3"/></hyperlinks>"#,
                r#"<hyperlinks><hyperlink ref="B2"/></hyperlinks>"#,
                &del,
            ),
            (
                "rowBreaks",
                r#"<rowBreaks count="2" manualBreakCount="1"><brk id="2" man="1"/><brk id="4"/></rowBreaks>"#,
                r#"<rowBreaks count="1" manualBreakCount="0"><brk id="3"/></rowBreaks>"#,
                &del,
            ),
        ] {
            check("", local, xml, want, e);
        }
    }

    #[test]
    fn elements_rewritten_more() {
        let (ins_c, del_c) = (edit(InsertCols, 2, 1), edit(DeleteCols, 2, 1));
        let (ins1, del3) = (edit(InsertRows, 1, 1), edit(DeleteRows, 3, 1));
        for (name, local, xml, want, e) in [
            (
                "cols grow",
                "cols",
                r#"<cols><col min="1" max="3" width="9"/></cols>"#,
                r#"<cols><col min="1" max="4" width="9"/></cols>"#,
                &ins_c,
            ),
            (
                "cols move",
                "cols",
                r#"<cols><col min="3" max="3" width="9"/></cols>"#,
                r#"<cols><col min="4" max="4" width="9"/></cols>"#,
                &ins_c,
            ),
            (
                "cols shrink",
                "cols",
                r#"<cols><col min="1" max="3" width="9"/></cols>"#,
                r#"<cols><col min="1" max="2" width="9"/></cols>"#,
                &del_c,
            ),
            (
                "cols removed",
                "cols",
                r#"<cols><col min="2" max="2" width="9"/></cols>"#,
                "",
                &del_c,
            ),
            (
                "cols on a row edit",
                "cols",
                r#"<cols><col min="2" max="2" width="9"/></cols>"#,
                r#"<cols><col min="2" max="2" width="9"/></cols>"#,
                &ins1,
            ),
            (
                "colBreaks",
                "colBreaks",
                r#"<colBreaks count="1" manualBreakCount="1"><brk id="3" max="1048575" man="1"/></colBreaks>"#,
                r#"<colBreaks count="1" manualBreakCount="1"><brk id="4" max="1048575" man="1"/></colBreaks>"#,
                &ins_c,
            ),
            (
                "pane",
                "sheetViews",
                r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="2" topLeftCell="A3" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>"#,
                r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="2" topLeftCell="A3" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>"#,
                &ins1,
            ),
            (
                "sqref cell removed",
                "conditionalFormatting",
                r#"<conditionalFormatting sqref="A1 A3 B2:B4"><cfRule type="expression" priority="1"><formula>TRUE</formula></cfRule></conditionalFormatting>"#,
                r#"<conditionalFormatting sqref="A1 B2:B3"><cfRule type="expression" priority="1"><formula>TRUE</formula></cfRule></conditionalFormatting>"#,
                &del3,
            ),
            (
                "sqref emptied",
                "conditionalFormatting",
                r#"<conditionalFormatting sqref="A3"><cfRule type="expression" priority="1"><formula>TRUE</formula></cfRule></conditionalFormatting>"#,
                "",
                &del3,
            ),
            (
                "dv removed, count",
                "dataValidations",
                r#"<dataValidations count="2"><dataValidation sqref="A3"/><dataValidation sqref="B5"/></dataValidations>"#,
                r#"<dataValidations count="1"><dataValidation sqref="B4"/></dataValidations>"#,
                &del3,
            ),
            (
                "protectedRanges before",
                "protectedRanges",
                r#"<protectedRanges><protectedRange sqref="A1" name="p"/></protectedRanges>"#,
                r#"<protectedRanges><protectedRange sqref="A1" name="p"/></protectedRanges>"#,
                &del3,
            ),
        ] {
            check(name, local, xml, want, e);
        }
        let x14 = r#"<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><xm:sqref>A5</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>"#;
        assert!(is_refused(element("extLst", x14, &own(), &ins1)));
        let ranges = r#"<protectedRanges><protectedRange sqref="A5" name="p"/></protectedRanges>"#;
        assert!(is_refused(element(
            "protectedRanges",
            ranges,
            &own(),
            &ins1
        )));
        check(
            "extLst before the point",
            "extLst",
            x14,
            x14,
            &edit(InsertRows, 9, 1),
        );
    }

    // A pane's topLeftCell is a scroll position, not a reference: it stays
    // under every shift, in every state (ruling C11).
    #[test]
    fn panes_stay() {
        let sel = |cell: &str| {
            format!(
                r#"<sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/><selection pane="bottomRight" activeCell="{cell}" sqref="{cell}"/></sheetView></sheetViews>"#
            )
        };
        let b2 = sel("C3");
        let scrolled = r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A173" activePane="bottomLeft" state="frozenSplit"/></sheetView></sheetViews>"#;
        for (name, xml, want, e) in [
            (
                "row delete inside the split",
                b2.as_str(),
                sel("C2").as_str(),
                &edit(DeleteRows, 1, 1),
            ),
            (
                "row insert before the split",
                b2.as_str(),
                sel("C6").as_str(),
                &edit(InsertRows, 1, 3),
            ),
            (
                "row insert at the split",
                b2.as_str(),
                sel("C4").as_str(),
                &edit(InsertRows, 2, 1),
            ),
            (
                "row delete after the split",
                b2.as_str(),
                sel("C2").as_str(),
                &edit(DeleteRows, 2, 1),
            ),
            (
                "row insert after the selection",
                b2.as_str(),
                b2.as_str(),
                &edit(InsertRows, 9, 1),
            ),
            (
                "column delete inside the split",
                b2.as_str(),
                sel("B3").as_str(),
                &edit(DeleteCols, 1, 1),
            ),
            (
                "column insert before the split",
                b2.as_str(),
                sel("E3").as_str(),
                &edit(InsertCols, 1, 2),
            ),
            (
                "column delete after the split",
                b2.as_str(),
                sel("B3").as_str(),
                &edit(DeleteCols, 2, 1),
            ),
            (
                "a scrolled frozenSplit pane, rows deleted above it",
                scrolled,
                scrolled,
                &edit(DeleteRows, 1, 10),
            ),
            (
                "a split pane stays",
                r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="2000" topLeftCell="A3"/></sheetView></sheetViews>"#,
                r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="2000" topLeftCell="A3"/></sheetView></sheetViews>"#,
                &edit(InsertRows, 1, 1),
            ),
        ] {
            check(name, "sheetViews", xml, want, e);
        }
        for state in [r#" state="split""#, ""] {
            let xml = format!(
                r#"<sheetViews><sheetView workbookViewId="0"><pane xSplit="2000" ySplit="1500" topLeftCell="C10" activePane="bottomRight"{state}/></sheetView></sheetViews>"#
            );
            for e in [
                edit(InsertRows, 1, 3),
                edit(DeleteRows, 1, 1),
                edit(InsertCols, 1, 1),
            ] {
                check("split pane", "sheetViews", &xml, &xml, &e);
            }
        }
    }

    // A delete that removes every cell a selection or dimension names
    // leaves it at its address.
    #[test]
    fn deleted_view_stays() {
        let del = edit(DeleteCols, 2, 1);
        for (local, xml, want) in [
            (
                "sheetViews",
                r#"<sheetViews><sheetView workbookViewId="0"><pane topLeftCell="B3"/><selection activeCell="B5" sqref="B5"/></sheetView></sheetViews>"#,
                r#"<sheetViews><sheetView workbookViewId="0"><pane topLeftCell="B3"/><selection activeCell="B5" sqref="B5"/></sheetView></sheetViews>"#,
            ),
            (
                "sheetViews",
                r#"<sheetViews><sheetView workbookViewId="0"><selection activeCell="D5" sqref="B5 D5"/></sheetView></sheetViews>"#,
                r#"<sheetViews><sheetView workbookViewId="0"><selection activeCell="C5" sqref="C5"/></sheetView></sheetViews>"#,
            ),
            (
                "dimension",
                r#"<dimension ref="B1:B9"/>"#,
                r#"<dimension ref="B1:B9"/>"#,
            ),
        ] {
            check("", local, xml, want, &del);
        }
        assert!(element("autoFilter", r#"<autoFilter ref="B1:B9"/>"#, &own(), &del).is_err());
    }

    // A merge stored as one cell moves and is kept; one a delete cuts to
    // one cell goes (ruling R4).
    #[test]
    fn one_cell_merges() {
        const END_TAG: &str = r#"<mergeCells><mergeCell ref="A6"></mergeCell></mergeCells>"#;
        for (name, xml, want, e) in [
            (
                "insert above moves it down",
                END_TAG,
                r#"<mergeCells><mergeCell ref="A7"></mergeCell></mergeCells>"#,
                &edit(InsertRows, 2, 1),
            ),
            (
                "insert below keeps it",
                END_TAG,
                END_TAG,
                &edit(InsertRows, 8, 1),
            ),
            (
                "delete above moves it up",
                END_TAG,
                r#"<mergeCells><mergeCell ref="A5"></mergeCell></mergeCells>"#,
                &edit(DeleteRows, 2, 1),
            ),
            (
                "delete of three above",
                r#"<mergeCells count="1"><mergeCell ref="C6"/></mergeCells>"#,
                r#"<mergeCells count="1"><mergeCell ref="C3"/></mergeCells>"#,
                &edit(DeleteRows, 2, 3),
            ),
            (
                "delete below keeps it",
                END_TAG,
                END_TAG,
                &edit(DeleteRows, 7, 1),
            ),
            (
                "delete of its row removes it",
                END_TAG,
                "",
                &edit(DeleteRows, 6, 1),
            ),
            (
                "delete of its row keeps the others",
                r#"<mergeCells count="2"><mergeCell ref="A6"/><mergeCell ref="B9"/></mergeCells>"#,
                r#"<mergeCells count="1"><mergeCell ref="B8"/></mergeCells>"#,
                &edit(DeleteRows, 6, 1),
            ),
            (
                "stored as a range of one cell",
                r#"<mergeCells count="1"><mergeCell ref="A6:A6"/></mergeCells>"#,
                r#"<mergeCells count="1"><mergeCell ref="A4:A4"/></mergeCells>"#,
                &edit(DeleteRows, 1, 2),
            ),
            (
                "column insert before moves it right",
                END_TAG,
                r#"<mergeCells><mergeCell ref="B6"></mergeCell></mergeCells>"#,
                &edit(InsertCols, 1, 1),
            ),
            (
                "column insert after keeps it",
                END_TAG,
                END_TAG,
                &edit(InsertCols, 2, 1),
            ),
            (
                "column delete before moves it left",
                r#"<mergeCells count="1"><mergeCell ref="D6"/></mergeCells>"#,
                r#"<mergeCells count="1"><mergeCell ref="B6"/></mergeCells>"#,
                &edit(DeleteCols, 1, 2),
            ),
            (
                "column delete of its column removes it",
                END_TAG,
                "",
                &edit(DeleteCols, 1, 1),
            ),
            (
                "column delete after keeps it",
                END_TAG,
                END_TAG,
                &edit(DeleteCols, 2, 1),
            ),
            (
                "a merge cut to one cell still goes",
                r#"<mergeCells count="1"><mergeCell ref="A5:A6"/></mergeCells>"#,
                "",
                &edit(DeleteRows, 6, 1),
            ),
        ] {
            check(name, "mergeCells", xml, want, e);
        }
    }

    // A selection an insert would push past the grid stays whole at its
    // address; others move.
    #[test]
    fn selection_at_edge() {
        let wrap = |cell: &str, sqref: &str| {
            format!(
                r#"<sheetViews><sheetView><selection activeCell="{cell}" sqref="{sqref}"/></sheetView></sheetViews>"#
            )
        };
        for (cell, sqref, want) in [
            ("A1048576", "A1048576", wrap("A1048576", "A1048576")),
            ("A9", "A9 A1048576", wrap("A9", "A9 A1048576")),
            ("A9", "A9", wrap("A10", "A10")),
        ] {
            let src = wrap(cell, sqref);
            check(sqref, "sheetViews", &src, &want, &edit(InsertRows, 5, 1));
        }
    }
}
