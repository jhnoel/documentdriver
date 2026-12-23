use crate::*;
use std::collections::HashSet;

use gostd::errors::new as new_error;
use gostd::{errorf, strconv, strings};
use ooxml_xmlscan as xmlscan;
use ooxml_xmlscan::{Kind, Token};

/// FilterOperatorEnum is the schema type of customFilter@operator.
pub const FILTER_OPERATOR_ENUM: &str = "x:ST_FilterOperator";

/// FilterKind is what a filterColumn's criteria element is.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum FilterKind {
    #[default]
    FilterNone = 0,
    FilterValues = 1,
    FilterCustom = 2,
    FilterOther = 3,
}

/// CustomFilter is one customFilter: Operator as stored ("" is the
/// schema default, equal) and Val, its value as decoded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomFilter {
    pub operator: String,
    pub val: String,
}

/// FilterColumn is one filterColumn of an autoFilter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FilterColumn {
    /// ColID is filterColumn@colId, the offset of the column from the
    /// filter's first column.
    pub col_id: i64,
    /// HiddenButton and NoButton are hiddenButton="1" and
    /// showButton="0" (the button settings; neither hides rows).
    pub hidden_button: bool,
    pub no_button: bool,
    /// Kind is what the criteria are.
    pub kind: FilterKind,
    /// Values and Blank are a FilterValues column's filter@val texts, in
    /// order, and filters@blank. Opaque is set when the filters element
    /// holds anything else (a dateGroupItem, a calendarType): criteria
    /// read cannot show faithfully.
    pub values: Vec<String>,
    pub blank: bool,
    /// Custom and And are a FilterCustom column's customFilter elements
    /// (one or two) and customFilters@and.
    pub custom: Vec<CustomFilter>,
    pub and: bool,
    /// What names the criteria element of a FilterOther column, or what
    /// makes a values or custom column Opaque.
    pub what: String,
    pub opaque: bool,
}

/// AutoFilter is a worksheet <autoFilter> read by ReadAutoFilter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AutoFilter {
    /// Root is the element's start tag.
    pub root: Token,
    /// Ref is autoFilter@ref as decoded; Box is it parsed, RefOK whether
    /// it parsed as one area of cells.
    pub ref_: String,
    pub box_: SheetBox,
    pub ref_ok: bool,
    /// Columns are its filterColumn children in order.
    pub columns: Vec<FilterColumn>,
    /// Sort is set when it holds a sortState, Ext when an extension list,
    /// Other when another child or text.
    pub sort: bool,
    pub ext: bool,
    pub other: bool,
}

impl AutoFilter {
    /// Criteria reports whether any column of f has criteria (they hide
    /// rows), or f holds an extension list (Excel 2010 criteria).
    pub fn criteria(&self) -> bool {
        self.ext
            || self
                .columns
                .iter()
                .any(|c| c.kind != FilterKind::FilterNone)
    }
}

impl Index {
    /// AutoFilterSpans returns the byte spans of the top-level autoFilter
    /// elements (main namespace) the scan met, in order. A sheet has at most
    /// one; a scan of a file with two returns both.
    pub fn auto_filter_spans(&self) -> Vec<[i64; 2]> {
        self.auto_filters.borrow().clone()
    }
}

/// ReadAutoFilter reads xml, one <autoFilter> element (any prefix) as
/// edit.Sheet.Element gives it. Errors: xml that is not one element
/// xmlscan can lex, a root other than autoFilter, a missing ref, a
/// filterColumn without a valid colId (0 to the grid's columns) or the
/// same colId twice. A ref that does not parse is not an error (RefOK).
pub fn read_auto_filter(xml: &str) -> std::result::Result<AutoFilter, gostd::Error> {
    let root = xmlscan::next(xml, 0)?;
    if !root.is_element() || root.local(xml) != "autoFilter" {
        return Err(new_error("sheet: not an autoFilter element"));
    }
    let mut f = AutoFilter {
        root,
        ..Default::default()
    };
    let Some(ref_) = xmlscan::find_attr(xml, root, "ref") else {
        return Err(new_error("sheet: autoFilter without ref"));
    };
    f.ref_ = ref_.value(xml).into_owned();
    if let Some((r, bad)) = xlsx_formula::parse_ref_body(&f.ref_)
        && !bad
        && r.kind == xlsx_formula::RangeKind::Cells
        && !f.ref_.contains('$')
    {
        let (r1, c1, r2, c2) = r.bounds();
        (f.box_, f.ref_ok) = (SheetBox { r1, c1, r2, c2 }, true);
    }
    let end = tag_element_end(xml, root)?;
    if end != xml.len() as i64 {
        return Err(new_error("sheet: trailing content after autoFilter"));
    }
    let mut ids = HashSet::new();
    let mut i = root.end;
    while root.kind == Kind::StartTag && i < end {
        let c = xmlscan::next(xml, i)?;
        i = c.end;
        match c.kind {
            Kind::Text => {
                if !strings::trim_space(sub(xml, c.start, c.end)).is_empty() {
                    f.other = true;
                }
                continue;
            }
            Kind::StartTag | Kind::EmptyTag => {}
            _ => continue, // a comment, a PI, the root's end tag
        }
        let cend = tag_element_end(xml, c)?;
        i = cend;
        match c.local(xml) {
            "filterColumn" => {
                let col = filter_column_of(xml, c, cend)?;
                if !ids.insert(col.col_id) {
                    return Err(errorf!("sheet: filterColumn colId {} twice", col.col_id));
                }
                f.columns.push(col);
            }
            "sortState" => f.sort = true,
            "extLst" => f.ext = true,
            _ => f.other = true,
        }
    }
    Ok(f)
}

/// filterColumnOf reads the filterColumn element whose start tag is t
/// and which ends at end. It is part of ReadAutoFilter.
pub(crate) fn filter_column_of(
    xml: &str,
    t: Token,
    end: i64,
) -> std::result::Result<FilterColumn, gostd::Error> {
    let mut col = FilterColumn::default();
    let Some(id) = xmlscan::find_attr(xml, t, "colId") else {
        return Err(new_error("sheet: filterColumn without colId"));
    };
    col.col_id = match strconv::atoi(&id.value(xml)) {
        Ok(n) if (0..xlsx_formula::MAX_COLS).contains(&n) => n,
        _ => return Err(new_error("sheet: filterColumn with an invalid colId")),
    };
    if let Some(a) = xmlscan::find_attr(xml, t, "hiddenButton") {
        col.hidden_button = xlsx_sml::is_true(&a.value(xml));
    }
    if let Some(a) = xmlscan::find_attr(xml, t, "showButton") {
        col.no_button = !xlsx_sml::is_true(&a.value(xml));
    }
    if t.kind == Kind::EmptyTag {
        return Ok(col);
    }
    let mut i = t.end;
    while i < end {
        let c = xmlscan::next(xml, i)?;
        i = c.end;
        if !c.is_element() {
            continue;
        }
        let cend = tag_element_end(xml, c)?;
        i = cend;
        if col.kind != FilterKind::FilterNone {
            (col.kind, col.what) = (
                FilterKind::FilterOther,
                "more than one criteria element".to_string(),
            );
            continue;
        }
        match c.local(xml) {
            "filters" => {
                col.kind = FilterKind::FilterValues;
                filters_of(xml, c, cend, &mut col);
            }
            "customFilters" => {
                col.kind = FilterKind::FilterCustom;
                custom_of(xml, c, cend, &mut col);
            }
            local => (col.kind, col.what) = (FilterKind::FilterOther, local.to_string()),
        }
    }
    Ok(col)
}

/// filtersOf reads a <filters> element (start tag t, ending at end) into
/// col: its filter values and blank flag; anything else (a
/// dateGroupItem, a calendarType) makes col Opaque.
pub(crate) fn filters_of(xml: &str, t: Token, end: i64, col: &mut FilterColumn) {
    for a in xmlscan::attrs(xml, t) {
        match a.name(xml) {
            "blank" => col.blank = xlsx_sml::is_true(&a.value(xml)),
            name => (col.opaque, col.what) = (true, format!("a filters {name} attribute")),
        }
    }
    if t.kind == Kind::EmptyTag {
        return;
    }
    let mut i = t.end;
    while i < end {
        let Ok(c) = xmlscan::next(xml, i) else {
            (col.opaque, col.what) = (true, "markup that does not lex".to_string());
            return;
        };
        i = c.end;
        if !c.is_element() {
            continue;
        }
        let Ok(cend) = tag_element_end(xml, c) else {
            (col.opaque, col.what) = (true, "markup that does not lex".to_string());
            return;
        };
        i = cend;
        match xmlscan::find_attr(xml, c, "val") {
            Some(v) if c.local(xml) == "filter" && c.kind == Kind::EmptyTag => {
                col.values.push(v.value(xml).into_owned())
            }
            _ => (col.opaque, col.what) = (true, c.local(xml).to_string()),
        }
    }
}

/// customOf reads a <customFilters> element (start tag t, ending at end)
/// into col: its and flag and customFilter children; anything else, or
/// none or more than two (the schema's bounds), makes col Opaque.
pub(crate) fn custom_of(xml: &str, t: Token, end: i64, col: &mut FilterColumn) {
    if let Some(a) = xmlscan::find_attr(xml, t, "and") {
        col.and = xlsx_sml::is_true(&a.value(xml));
    }
    if t.kind == Kind::StartTag {
        let mut i = t.end;
        while i < end {
            let Ok(c) = xmlscan::next(xml, i) else {
                (col.opaque, col.what) = (true, "markup that does not lex".to_string());
                return;
            };
            i = c.end;
            if !c.is_element() {
                continue;
            }
            let Ok(cend) = tag_element_end(xml, c) else {
                (col.opaque, col.what) = (true, "markup that does not lex".to_string());
                return;
            };
            i = cend;
            if c.local(xml) != "customFilter" || c.kind == Kind::StartTag {
                (col.opaque, col.what) = (true, c.local(xml).to_string());
                continue;
            }
            let attr = |name| {
                xmlscan::find_attr(xml, c, name)
                    .map(|a| a.value(xml).into_owned())
                    .unwrap_or_default()
            };
            col.custom.push(CustomFilter {
                operator: attr("operator"),
                val: attr("val"),
            });
        }
    }
    if col.custom.is_empty() || col.custom.len() > 2 {
        (col.opaque, col.what) = (
            true,
            format!("a customFilters element with {} filters", col.custom.len()),
        );
    }
}

/// ShownColumn is one filterColumn as read shows it and
/// range.set_auto_filter takes it back: Col, the sheet column (1-based);
/// Values and Blank, or Custom and And, as FilterColumn holds them, the
/// operators in snake_case (ShownEnum).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShownColumn {
    pub col: i64,
    pub values: Vec<String>,
    pub blank: bool,
    pub custom: Vec<ShownCustom>,
    pub and: bool,
}

/// ShownCustom is one custom condition as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShownCustom {
    pub operator: String,
    pub value: String,
}

/// ShowAutoFilter returns the columns of f that read shows faithfully (a
/// list of values, or one or two custom conditions whose operators are
/// schema values), in stored order, and one reason for each thing it
/// leaves out: other criteria, button settings, a column outside the
/// filter's range, a sort state, an extension list, other markup. f's
/// ref must parse (RefOK); otherwise nothing is shown.
pub fn show_auto_filter(f: &AutoFilter) -> (Vec<ShownColumn>, Vec<String>) {
    let mut out = Vec::new();
    let mut left = Vec::new();
    if !f.ref_ok {
        return (
            out,
            vec!["the filter's range does not parse; its criteria are not shown".to_string()],
        );
    }
    for c in &f.columns {
        let col = f.box_.c1 + c.col_id;
        let name = if col <= f.box_.c2 {
            format!("column {}", xlsx_formula::column_name(col))
        } else {
            format!("column {} of the filter", c.col_id + 1)
        };
        if col > f.box_.c2 {
            left.push(format!("the filter has criteria or settings for a {name} outside its range; they are not shown"));
            continue;
        }
        if c.kind == FilterKind::FilterOther {
            left.push(format!(
                "the filter's criteria on {name} ({}) are read-only and not shown",
                c.what
            ));
            continue;
        }
        if c.opaque {
            left.push(format!(
                "the filter's criteria on {name} hold {}, which auto_filter cannot show; they are read-only and not shown",
                c.what
            ));
            continue;
        }
        if c.hidden_button || c.no_button {
            left.push(format!(
                "the filter's button setting on {name} is not shown"
            ));
        }
        let custom: Option<Vec<ShownCustom>> = c
            .custom
            .iter()
            .map(|cf| {
                let op = if cf.operator.is_empty() {
                    "equal"
                } else {
                    &cf.operator
                };
                Some(ShownCustom {
                    operator: shown_enum(FILTER_OPERATOR_ENUM, op)?,
                    value: cf.val.clone(),
                })
            })
            .collect();
        match custom {
            None => left.push(format!(
                "the filter's criteria on {name} have an operator that is not a schema value; they are read-only and not shown"
            )),
            Some(custom) if c.kind != FilterKind::FilterNone => {
                out.push(ShownColumn { col, values: c.values.clone(), blank: c.blank, custom, and: c.and });
            }
            Some(_) => {}
        }
    }
    if f.sort {
        left.push("the filter's sort state is not shown".to_string());
    }
    if f.ext {
        left.push("the filter holds an extension list (Excel 2010 criteria), which is read-only and not shown".to_string());
    }
    if f.other {
        left.push("the filter holds markup the tool does not model; it is not shown".to_string());
    }
    (out, left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read() {
        let filter = |ref_: &str, r2, c2, columns| AutoFilter {
            ref_: ref_.into(),
            box_: SheetBox {
                r1: 1,
                c1: 1,
                r2,
                c2,
            },
            ref_ok: true,
            columns,
            ..Default::default()
        };
        let custom = |operator: &str, val: &str| CustomFilter {
            operator: operator.into(),
            val: val.into(),
        };
        let column = |col_id, kind| FilterColumn {
            col_id,
            kind,
            ..Default::default()
        };
        for (xml, want) in [
            (
                r#"<autoFilter ref="A1:H558"/>"#,
                filter("A1:H558", 558, 8, vec![]),
            ),
            (
                r#"<autoFilter ref="A1:B13" xr:uid="{2F}"><filterColumn colId="1"><filters blank="1"><filter val="April"/><filter val="May &amp; June"/></filters></filterColumn></autoFilter>"#,
                filter(
                    "A1:B13",
                    13,
                    2,
                    vec![FilterColumn {
                        values: vec!["April".into(), "May & June".into()],
                        blank: true,
                        ..column(1, FilterKind::FilterValues)
                    }],
                ),
            ),
            (
                r#"<autoFilter ref="A1:C5"><filterColumn colId="2"><customFilters and="true"><customFilter operator="equal" val="4"/><customFilter operator="lessThan" val="9"/></customFilters></filterColumn></autoFilter>"#,
                filter(
                    "A1:C5",
                    5,
                    3,
                    vec![FilterColumn {
                        and: true,
                        custom: vec![custom("equal", "4"), custom("lessThan", "9")],
                        ..column(2, FilterKind::FilterCustom)
                    }],
                ),
            ),
            (
                r#"<autoFilter ref="A1:B4"><filterColumn colId="1"><filters><dateGroupItem year="2017" dateTimeGrouping="year"/></filters></filterColumn></autoFilter>"#,
                filter(
                    "A1:B4",
                    4,
                    2,
                    vec![FilterColumn {
                        opaque: true,
                        what: "dateGroupItem".into(),
                        ..column(1, FilterKind::FilterValues)
                    }],
                ),
            ),
            (
                r#"<autoFilter ref="A1:A11"><filterColumn colId="0"><top10 val="4" filterVal="7"/></filterColumn></autoFilter>"#,
                filter(
                    "A1:A11",
                    11,
                    1,
                    vec![FilterColumn {
                        what: "top10".into(),
                        ..column(0, FilterKind::FilterOther)
                    }],
                ),
            ),
            (
                r#"<autoFilter ref="A1:K1"><filterColumn colId="3" showButton="0"/></autoFilter>"#,
                filter(
                    "A1:K1",
                    1,
                    11,
                    vec![FilterColumn {
                        no_button: true,
                        ..column(3, FilterKind::FilterNone)
                    }],
                ),
            ),
            (
                "<autoFilter ref=\"A1:B4\">\n <sortState ref=\"A2:B4\"><sortCondition ref=\"A2:A4\"/></sortState></autoFilter>",
                AutoFilter {
                    sort: true,
                    ..filter("A1:B4", 4, 2, vec![])
                },
            ),
            (
                r##"<autoFilter ref="#REF!"></autoFilter>"##,
                AutoFilter {
                    ref_: "#REF!".into(),
                    ..Default::default()
                },
            ),
        ] {
            let got = AutoFilter {
                root: Token::default(),
                ..read_auto_filter(xml).unwrap()
            };
            assert_eq!(got, want, "{xml}");
        }
        for bad in [
            "",
            "<filters/>",
            "<autoFilter/>",
            r#"<autoFilter ref="A1"><filterColumn/></autoFilter>"#,
            r#"<autoFilter ref="A1"><filterColumn colId="0"/><filterColumn colId="0"/></autoFilter>"#,
            r#"<autoFilter ref="A1"/><autoFilter ref="A2"/>"#,
        ] {
            assert!(
                read_auto_filter(bad).is_err(),
                "{bad:?} read without an error"
            );
        }
    }

    #[test]
    fn criteria() {
        for (inner, want) in [
            (r#"<filterColumn colId="0" hiddenButton="1"/>"#, false),
            (
                r#"<filterColumn colId="0"><filters blank="1"/></filterColumn>"#,
                true,
            ),
            (r#"<extLst><ext uri="{x}"/></extLst>"#, true),
            (
                r#"<filterColumn colId="1"><colorFilter dxfId="0"/></filterColumn>"#,
                true,
            ),
            (
                r#"<sortState ref="A2:B2"><sortCondition ref="A2"/></sortState>"#,
                false,
            ),
        ] {
            let f = read_auto_filter(&format!(r#"<autoFilter ref="A1:B2">{inner}</autoFilter>"#))
                .unwrap();
            assert_eq!(f.criteria(), want, "{inner}");
        }
    }
}
