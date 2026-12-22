use crate::*;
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
pub fn col_runs(cols: &str) -> std::result::Result<(ooxml_xmlscan::Token, Vec<ColRun>), gostd::Error> {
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
    let lo = strconv::atoi(&min_attr.value(cols)).map_err(|err| errorf!(wrap err; "sheet: col min is not a number: {err}"))?;
    let hi = strconv::atoi(&max_attr.value(cols)).map_err(|err| errorf!(wrap err; "sheet: col max is not a number: {err}"))?;
    if lo < 1 || hi > xlsx_formula::MAX_COLS || lo > hi {
        return Err(errorf!("sheet: invalid col run {lo}..{hi}"));
    }
    let end = tag_element_end(cols, t)?;
    Ok((ColRun { start: t.start, end, tag: t, min: lo, max: hi, min_attr, max_attr }, end))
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
    let mut list = MergeList { root, content_end: root.end, ..Default::default() };
    if let Some(count) = xmlscan::find_attr(merge_cells, root, "count") {
        list.count = count;
        list.has_count = true;
    }
    if root.kind == Kind::EmptyTag {
        if root.end != len {
            return Err(new_error("sheet: trailing content after mergeCells element"));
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
                    return Err(new_error("sheet: trailing content after mergeCells element"));
                }
                list.content_end = t.start;
                return Ok(list);
            }
            Kind::StartTag | Kind::EmptyTag => {
                if t.local(merge_cells) != "mergeCell" {
                    return Err(errorf!("sheet: unexpected mergeCells child {}", q(t.name(merge_cells))));
                }
                let Some(ref_attr) = xmlscan::find_attr(merge_cells, t, "ref") else {
                    return Err(new_error("sheet: mergeCell missing ref"));
                };
                let ref_ = ref_attr.raw(merge_cells);
                let Some(area) = xlsx_formula::parse_area(ref_) else {
                    return Err(errorf!("sheet: invalid merge ref {}", q(ref_)));
                };
                let end = tag_element_end(merge_cells, t)?;
                list.cells.push(MergeCell { start: t.start, end, ref_: ref_.to_string(), area });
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
/// totalsRowFormula), local naming which: rule is the index of the
/// cfRule, dataValidation or tableColumn it belongs to (for a caller that
/// drops a whole rule), xml[start:end] the text as written (CDATA
/// sections included) and text its decoded value. Another local yields
/// nothing. An error from yield stops the walk and is returned.
pub fn formula_texts(local: &str, xml: &str, yield_: &mut dyn FnMut(i64, i64, i64, &str) -> std::result::Result<(), gostd::Error>) -> std::result::Result<(), gostd::Error> {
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
                    yield_(top.rule, t.start, t.end, &xmlscan::decode_text(sub(xml, t.start, t.end)))?;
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
                    stack.push(Open { name, local: local_name, rule: -1, is_formula: false });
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
                } else if stack.len() == rule_depth + 1 && stack[rule_depth].local == rule_local && is_formula(local_name) {
                    formula = true;
                    rule = stack[rule_depth].rule;
                }
                if t.kind == Kind::EmptyTag {
                    continue;
                }
                stack.push(Open { name, local: local_name, rule, is_formula: formula });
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
