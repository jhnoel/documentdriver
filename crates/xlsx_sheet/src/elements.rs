use gostd::errors::new as new_error;
use gostd::{errorf, fmt::q, strconv, strings};
use ooxml_xmlscan as xmlscan;
use ooxml_xmlscan::{Kind, Token};

/// ColRun is one <col> of a <cols> element: its whole element span
/// cols[Start:End], its start tag, its min and max values and their
/// attributes (for spans to rewrite).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ColRun {
    pub start: i64,
    pub end: i64,
    pub tag: ooxml_xmlscan::Token,
    pub min: i64,
    pub max: i64,
    pub min_attr: ooxml_xmlscan::Attr,
    pub max_attr: ooxml_xmlscan::Attr,
}

/// ColRuns returns the root start tag of cols (a <cols> element, any
/// prefix) and its runs in order. Comments, processing instructions and
/// whitespace between runs are skipped. Errors: a child other than col, a
/// missing or non-numeric min or max, min > max, runs out of order or
/// overlapping, a run past column XFD, and bytes xmlscan cannot lex.
pub fn col_runs(
    cols: &str,
) -> std::result::Result<(ooxml_xmlscan::Token, Vec<ColRun>), gostd::Error> {
    if cols.is_empty() {
        return Err(new_error("sheet: empty cols element"));
    }
    let root = xmlscan::next(cols, 0)?;
    if !root.is_element() || root.local(cols) != "cols" {
        return Err(new_error("sheet: invalid cols element"));
    }
    let len = cols.len() as i64;
    if root.kind == Kind::EmptyTag {
        if root.end != len {
            return Err(new_error("sheet: trailing content after cols element"));
        }
        return Ok((root, Vec::new()));
    }
    let mut runs = Vec::new();
    let mut prev = 0;
    let mut i = root.end;
    loop {
        if i >= len {
            return Err(new_error("sheet: unclosed cols element"));
        }
        let t = xmlscan::next(cols, i)?;
        match t.kind {
            Kind::Comment | Kind::PI => i = t.end,
            Kind::Text => {
                if !strings::trim_space(sub(cols, t.start, t.end)).is_empty() {
                    return Err(new_error("sheet: unexpected cols content"));
                }
                i = t.end;
            }
            Kind::EndTag => {
                if t.name(cols) != root.name(cols) {
                    return Err(new_error("sheet: mismatched cols end tag"));
                }
                if t.end != len {
                    return Err(new_error("sheet: trailing content after cols element"));
                }
                return Ok((root, runs));
            }
            Kind::StartTag | Kind::EmptyTag => {
                if t.local(cols) != "col" {
                    return Err(errorf!("sheet: unexpected cols child {}", q(t.name(cols))));
                }
                let (run, end) = col_run(cols, t)?;
                if run.min <= prev {
                    return Err(new_error("sheet: column runs out of order or overlapping"));
                }
                prev = run.max;
                runs.push(run);
                i = end;
            }
            _ => return Err(new_error("sheet: unexpected cols child")),
        }
    }
}

/// colRun reads one <col> tag of cols: its min and max values and their
/// attributes, and its whole element end. It is part of ColRuns.
pub(crate) fn col_run(cols: &str, t: Token) -> std::result::Result<(ColRun, i64), gostd::Error> {
    let Some(min_attr) = xmlscan::find_attr(cols, t, "min") else {
        return Err(new_error("sheet: col missing min"));
    };
    let Some(max_attr) = xmlscan::find_attr(cols, t, "max") else {
        return Err(new_error("sheet: col missing max"));
    };
    let lo = strconv::atoi(&min_attr.value(cols))
        .map_err(|err| errorf!(wrap err; "sheet: col min is not a number: {err}"))?;
    let hi = strconv::atoi(&max_attr.value(cols))
        .map_err(|err| errorf!(wrap err; "sheet: col max is not a number: {err}"))?;
    if lo < 1 || hi > xlsx_formula::MAX_COLS || lo > hi {
        return Err(errorf!("sheet: invalid col run {lo}..{hi}"));
    }
    let end = tag_element_end(cols, t)?;
    Ok((
        ColRun {
            start: t.start,
            end,
            tag: t,
            min: lo,
            max: hi,
            min_attr,
            max_attr,
        },
        end,
    ))
}

/// MergeCell is one <mergeCell> of a <mergeCells> element: its whole
/// element span, its ref as written and that ref parsed
/// (formula.ParseArea).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MergeCell {
    pub start: i64,
    pub end: i64,
    pub ref_: String,
    pub area: xlsx_formula::Range,
}

/// MergeList is a <mergeCells> element read: its root start tag, where
/// its content ends (the start of </mergeCells>; Root.End for an empty
/// tag), its count attribute when it has one, and its cells in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MergeList {
    pub root: Token,
    pub content_end: i64,
    pub count: ooxml_xmlscan::Attr,
    pub has_count: bool,
    pub cells: Vec<MergeCell>,
}

/// Merges reads a <mergeCells> element (any prefix). Errors: a child
/// other than mergeCell, a mergeCell without a ref or whose ref is not an
/// A1 cell or area, content other than whitespace and comments, and bytes
/// xmlscan cannot lex.
pub fn merges(merge_cells: &str) -> std::result::Result<MergeList, gostd::Error> {
    if merge_cells.is_empty() {
        return Err(new_error("sheet: empty mergeCells element"));
    }
    let root = xmlscan::next(merge_cells, 0)?;
    if !root.is_element() || root.local(merge_cells) != "mergeCells" {
        return Err(new_error("sheet: invalid mergeCells element"));
    }
    let len = merge_cells.len() as i64;
    let mut list = MergeList {
        root,
        content_end: root.end,
        ..Default::default()
    };
    if let Some(count) = xmlscan::find_attr(merge_cells, root, "count") {
        list.count = count;
        list.has_count = true;
    }
    if root.kind == Kind::EmptyTag {
        if root.end != len {
            return Err(new_error(
                "sheet: trailing content after mergeCells element",
            ));
        }
        return Ok(list);
    }
    let mut i = root.end;
    loop {
        if i >= len {
            return Err(new_error("sheet: unclosed mergeCells element"));
        }
        let t = xmlscan::next(merge_cells, i)?;
        match t.kind {
            Kind::Comment => i = t.end,
            Kind::Text => {
                if !strings::trim_space(sub(merge_cells, t.start, t.end)).is_empty() {
                    return Err(new_error("sheet: unexpected mergeCells content"));
                }
                i = t.end;
            }
            Kind::EndTag => {
                if t.name(merge_cells) != root.name(merge_cells) {
                    return Err(new_error("sheet: mismatched mergeCells end tag"));
                }
                if t.end != len {
                    return Err(new_error(
                        "sheet: trailing content after mergeCells element",
                    ));
                }
                list.content_end = t.start;
                return Ok(list);
            }
            Kind::StartTag | Kind::EmptyTag => {
                if t.local(merge_cells) != "mergeCell" {
                    return Err(errorf!(
                        "sheet: unexpected mergeCells child {}",
                        q(t.name(merge_cells))
                    ));
                }
                let Some(ref_attr) = xmlscan::find_attr(merge_cells, t, "ref") else {
                    return Err(new_error("sheet: mergeCell missing ref"));
                };
                let ref_ = ref_attr.raw(merge_cells);
                let Some(area) = xlsx_formula::parse_area(ref_) else {
                    return Err(errorf!("sheet: invalid merge ref {}", q(ref_)));
                };
                let end = tag_element_end(merge_cells, t)?;
                list.cells.push(MergeCell {
                    start: t.start,
                    end,
                    ref_: ref_.to_string(),
                    area,
                });
                i = end;
            }
            _ => return Err(new_error("sheet: unexpected mergeCells content")),
        }
    }
}

/// FormulaTexts calls yield for each formula text of a
/// conditionalFormatting element (cfRule/formula), a dataValidations
/// element (dataValidation/formula1 and formula2) or a table part's root
/// (tableColumns/tableColumn/calculatedColumnFormula and
/// totalsRowFormula), local naming which, and for each threshold of a
/// conditional format that can hold a formula (threshold_text):
/// rule is the index of the cfRule, dataValidation or tableColumn it
/// belongs to (for a caller that drops a whole rule), xml[start:end] the text as written (CDATA
/// sections included) and text its decoded value. Another local yields
/// nothing. An error from yield stops the walk and is returned.
pub fn formula_texts(
    local: &str,
    xml: &str,
    yield_: &mut dyn FnMut(i64, i64, i64, &str) -> std::result::Result<(), gostd::Error>,
) -> std::result::Result<(), gostd::Error> {
    // The rule element's local name and depth below the root.
    let (rule_local, rule_depth) = match local {
        "conditionalFormatting" => ("cfRule", 1),
        "dataValidations" => ("dataValidation", 1),
        "table" => ("tableColumn", 2),
        _ => return Ok(()),
    };
    if xml.is_empty() {
        return Err(new_error("sheet: empty element"));
    }
    let is_formula = |name: &str| match local {
        "conditionalFormatting" => name == "formula",
        "table" => name == "calculatedColumnFormula" || name == "totalsRowFormula",
        _ => name == "formula1" || name == "formula2",
    };
    struct Open<'a> {
        name: &'a str,
        local: &'a str,
        rule: i64,
        is_formula: bool,
    }
    let len = xml.len() as i64;
    let mut stack: Vec<Open> = Vec::new();
    let mut next_rule = 0;
    let mut root_seen = false;
    let mut i = 0;
    while i < len {
        let t = xmlscan::next(xml, i)?;
        i = t.end;
        match t.kind {
            Kind::Comment | Kind::PI => {}
            Kind::Text => {
                if let Some(top) = stack.last().filter(|top| top.is_formula) {
                    yield_(
                        top.rule,
                        t.start,
                        t.end,
                        &xmlscan::decode_text(sub(xml, t.start, t.end)),
                    )?;
                }
            }
            Kind::CData => {
                if let Some(top) = stack.last().filter(|top| top.is_formula) {
                    yield_(top.rule, t.start, t.end, sub(xml, t.start + 9, t.end - 3))?;
                }
            }
            Kind::EndTag => {
                if stack.last().is_none_or(|top| top.name != t.name(xml)) {
                    return Err(new_error("sheet: mismatched tag"));
                }
                stack.pop();
                if stack.is_empty() && t.end != len {
                    return Err(new_error("sheet: trailing content after root element"));
                }
            }
            Kind::StartTag | Kind::EmptyTag => {
                let name = t.name(xml);
                let local_name = t.local(xml);
                if !root_seen {
                    if local_name != local {
                        return Err(errorf!("sheet: unexpected root {}", q(name)));
                    }
                    root_seen = true;
                    if t.kind == Kind::EmptyTag {
                        if t.end != len {
                            return Err(new_error("sheet: trailing content after root element"));
                        }
                        return Ok(());
                    }
                    stack.push(Open {
                        name,
                        local: local_name,
                        rule: -1,
                        is_formula: false,
                    });
                    continue;
                }
                if stack.is_empty() {
                    return Err(new_error("sheet: multiple roots"));
                }
                let mut rule = -1;
                let mut formula = false;
                if stack.len() == rule_depth && local_name == rule_local {
                    rule = next_rule;
                    next_rule += 1;
                } else if stack.len() == rule_depth + 1
                    && stack[rule_depth].local == rule_local
                    && is_formula(local_name)
                {
                    formula = true;
                    rule = stack[rule_depth].rule;
                } else if local == "conditionalFormatting"
                    && stack.len() == rule_depth + 2
                    && stack[rule_depth].local == rule_local
                    && let Some(a) = crate::thresholds::threshold_text(xml, t)
                {
                    yield_(
                        stack[rule_depth].rule,
                        a.value_start,
                        a.value_end,
                        &a.value(xml),
                    )?;
                }
                if t.kind == Kind::EmptyTag {
                    continue;
                }
                stack.push(Open {
                    name,
                    local: local_name,
                    rule,
                    is_formula: formula,
                });
            }
            _ => return Err(new_error("sheet: unexpected markup")),
        }
    }
    if !root_seen || !stack.is_empty() {
        return Err(new_error("sheet: incomplete XML"));
    }
    Ok(())
}

/// sub is s[start:end]; both are token or name boundaries of s.
pub(crate) fn sub(s: &str, start: i64, end: i64) -> &str {
    &s[start as usize..end as usize]
}

/// tag_element_end is the offset just past the element whose start or
/// empty tag is t.
pub(crate) fn tag_element_end(xml: &str, t: Token) -> gostd::Result<i64> {
    if t.kind == Kind::StartTag {
        return Ok(xmlscan::element_end(xml, t)?.1);
    }
    Ok(t.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn col_runs_read() {
        let cases: [(&str, &[(i64, i64)]); 9] = [
            (
                r#"<cols><col min="2" max="5" width="9"/></cols>"#,
                &[(2, 5)],
            ),
            ("<cols><col max='5' min='2'/></cols>", &[(2, 5)]),
            (r#"<cols><col min="2" max="5"/></cols>"#, &[(2, 5)]),
            (
                r#"<cols><!-- <col min="1" max="1"/> --><col min="2" max="2"/></cols>"#,
                &[(2, 2)],
            ),
            (
                r#"<cols><col min="1" max="1"></col><col min="3" max="3"/></cols>"#,
                &[(1, 1), (3, 3)],
            ),
            (
                r#"<x:cols><x:col min='1' max='4' hidden="1" style="3" extra="a&gt;b"/></x:cols>"#,
                &[(1, 4)],
            ),
            ("<cols/>", &[]),
            ("<cols></cols>", &[]),
            (
                r#"<cols> <col min="1" max="1"/> <?p?> <!--c--> <col min="2" max="2"/> </cols>"#,
                &[(1, 1), (2, 2)],
            ),
        ];
        for (src, want) in cases {
            let (root, runs) = col_runs(src).unwrap();
            assert_eq!(root.local(src), "cols", "{src}");
            assert_eq!(
                runs.iter().map(|r| (r.min, r.max)).collect::<Vec<_>>(),
                want,
                "{src}"
            );
            for r in &runs {
                assert_eq!(r.tag.local(src), "col");
                assert!(sub(src, r.start, r.end).starts_with('<'));
                assert_eq!(r.min_attr.value(src), r.min.to_string());
                assert_eq!(r.max_attr.value(src), r.max.to_string());
            }
        }
        let src = r#"<cols><col min="1" max="1"></col><col min="3" max="3"/></cols>"#;
        let (_, runs) = col_runs(src).unwrap();
        assert_eq!(
            sub(src, runs[0].start, runs[0].end),
            r#"<col min="1" max="1"></col>"#
        );
        assert_eq!(
            sub(src, runs[1].start, runs[1].end),
            r#"<col min="3" max="3"/>"#
        );

        for bad in [
            r#"<cols><col min="x" max="2"/></cols>"#,
            r#"<cols><col min="2" max="3"/><col min="3" max="4"/></cols>"#,
            r#"<cols><col min="2"/></cols>"#,
            r#"<cols><col max="2"/></cols>"#,
            r#"<cols><col min="3" max="2"/></cols>"#,
            r#"<cols><col min="0" max="1"/></cols>"#,
            r#"<cols><col min="1" max="16385"/></cols>"#,
            "<cols><foo/></cols>",
            "<cols>text</cols>",
            r#"<cols><col min="1" max="2"</cols>"#,
            r#"<rows><col min="1" max="1"/></rows>"#,
            r#"<cols><col min="2" max="2"/><col min="1" max="1"/></cols>"#,
            "<cols>t",
            "",
        ] {
            assert!(col_runs(bad).is_err(), "accepted {bad:?}");
        }
    }

    #[test]
    fn merges_read() {
        let src = r#"<x:mergeCells count='9'><x:mergeCell ref="$B$2:$A$1"/> <x:mergeCell ref="D4:E5"/></x:mergeCells>"#;
        let m = merges(src).unwrap();
        assert_eq!(m.root.local(src), "mergeCells");
        assert!(m.has_count);
        assert_eq!(m.count.raw(src), "9");
        assert_eq!(&src[m.content_end as usize..], "</x:mergeCells>");
        assert_eq!(
            m.cells.iter().map(|c| c.ref_.as_str()).collect::<Vec<_>>(),
            ["$B$2:$A$1", "D4:E5"]
        );
        assert_eq!(
            m.cells.iter().map(|c| c.area.string()).collect::<Vec<_>>(),
            ["A1:B2", "D4:E5"]
        );
        for c in &m.cells {
            assert!(
                c.start >= m.root.end
                    && c.end <= m.content_end
                    && sub(src, c.start, c.end).starts_with('<')
            );
        }

        let m = merges("<mergeCells/>").unwrap();
        assert!(m.cells.is_empty() && !m.has_count && m.content_end == 13);
        let src = r#"<mergeCells><mergeCell ref="A1:B1"></mergeCell></mergeCells>"#;
        let m = merges(src).unwrap();
        assert_eq!(
            sub(src, m.cells[0].start, m.cells[0].end),
            r#"<mergeCell ref="A1:B1"></mergeCell>"#
        );
        let m = merges(r#"<mergeCells> <!--c--> <mergeCell ref="A1"/> </mergeCells>"#).unwrap();
        assert_eq!((m.cells.len(), m.cells[0].ref_.as_str()), (1, "A1"));

        for bad in [
            "<mergeCells><mergeCell/></mergeCells>",
            r#"<mergeCells><mergeCell ref="bogus"/></mergeCells>"#,
            "<mergeCells>",
            r#"<mergeCells><mergeCell ref="1:2"/></mergeCells>"#,
            "<mergeCells><foo/></mergeCells>",
            "<mergeCells>text</mergeCells>",
            r#"<mergeCells><?p?><mergeCell ref="A1"/></mergeCells>"#,
            "<other/>",
            "",
        ] {
            assert!(merges(bad).is_err(), "accepted {bad:?}");
        }
    }

    /// hits collects each formula as its rule, its text as written and decoded.
    fn hits(local: &str, xml: &str) -> gostd::Result<Vec<(i64, String, String)>> {
        let mut out = Vec::new();
        formula_texts(local, xml, &mut |rule, start, end, text| {
            out.push((rule, sub(xml, start, end).to_string(), text.to_string()));
            Ok(())
        })?;
        Ok(out)
    }

    #[test]
    fn formula_texts_read() {
        let cf = r#"<conditionalFormatting sqref="A1:A5"><cfRule><formula>A4&gt;0</formula></cfRule></conditionalFormatting>"#;
        let table = concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            "\n",
            r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="1" name="T" ref="A1:C3">"#,
            r#"<autoFilter ref="A1:C2"/><tableColumns count="3"><tableColumn id="1" name="A"/>"#,
            r#"<tableColumn id="2" name="B"><calculatedColumnFormula>Gone!A1*2</calculatedColumnFormula></tableColumn>"#,
            r#"<tableColumn id="3" name="C"><totalsRowFormula>SUM(Sales[Qty])&gt;0</totalsRowFormula></tableColumn>"#,
            r#"</tableColumns><tableStyleInfo name="TableStyleMedium2"/></table>"#
        );
        let cases: [(&str, &str, &[(i64, &str, &str)]); 9] = [
            ("conditionalFormatting", cf, &[(0, "A4&gt;0", "A4>0")]),
            (
                "dataValidations",
                r#"<dataValidations count="2"><dataValidation sqref="A3"><formula1><nested/></formula1></dataValidation><dataValidation sqref="B5"><formula1>A4&gt;0</formula1></dataValidation></dataValidations>"#,
                &[(1, "A4&gt;0", "A4>0")],
            ),
            (
                "dataValidations",
                "<dataValidations><dataValidation><formula1>Budget!A1</formula1><formula2>Budget!B1</formula2></dataValidation></dataValidations>",
                &[(0, "Budget!A1", "Budget!A1"), (0, "Budget!B1", "Budget!B1")],
            ),
            (
                "conditionalFormatting",
                "<conditionalFormatting><cfRule><formula><![CDATA[Budget!A1>0]]></formula></cfRule></conditionalFormatting>",
                &[(0, "<![CDATA[Budget!A1>0]]>", "Budget!A1>0")],
            ),
            (
                "dataValidations",
                "<dataValidations><dataValidation><formula1>A&amp;B&#60;C</formula1></dataValidation></dataValidations>",
                &[(0, "A&amp;B&#60;C", "A&B<C")],
            ),
            (
                "dataValidations",
                "<x:dataValidations><x:dataValidation><x:formula1>A1</x:formula1></x:dataValidation></x:dataValidations>",
                &[(0, "A1", "A1")],
            ),
            (
                "dataValidations",
                "<dataValidations><dataValidation/><dataValidation><formula1>A1</formula1></dataValidation></dataValidations>",
                &[(1, "A1", "A1")],
            ),
            ("other", "not xml", &[]),
            (
                "table",
                table,
                &[
                    (1, "Gone!A1*2", "Gone!A1*2"),
                    (2, "SUM(Sales[Qty])&gt;0", "SUM(Sales[Qty])>0"),
                ],
            ),
        ];
        for (local, xml, want) in cases {
            let got = hits(local, xml).unwrap();
            let got: Vec<_> = got
                .iter()
                .map(|(r, raw, text)| (*r, raw.as_str(), text.as_str()))
                .collect();
            assert_eq!(got, want, "{xml}");
        }

        let stop = new_error("stop");
        let err = formula_texts("conditionalFormatting", cf, &mut |_, _, _, _| {
            Err(stop.clone())
        })
        .unwrap_err();
        assert!(err.is(&stop));

        for (local, bad) in [
            ("conditionalFormatting", "<conditionalFormatting><cfRule>"),
            (
                "dataValidations",
                "<dataValidations><dataValidation><formula1>A1</dataValidation></dataValidations>",
            ),
            ("dataValidations", ""),
            ("conditionalFormatting", "<dataValidations/>"),
        ] {
            assert!(hits(local, bad).is_err(), "accepted {bad:?}");
        }
    }
}
