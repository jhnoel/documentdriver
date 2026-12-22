use crate::*;
use std::sync::LazyLock;

use gostd::errors::new as new_error;
use gostd::{errorf, fmt::q, strconv, strings};
use ooxml_xmlscan as xmlscan;
use ooxml_xmlscan::{Kind, Token};

/// The schema types of a cfRule's enumerated attributes.
pub const CF_TYPE_ENUM: &str = "x:ST_CfType";

pub const CF_OPERATOR_ENUM: &str = "x:ST_ConditionalFormattingOperator";

/// CFBlock is one <conditionalFormatting> element: its byte span in the
/// xml read, its start tag, its sqref decoded and parsed (as
/// Validation's), its pivot flag and its rules in order. Opaque is true
/// when it holds a child other than cfRule (an extLst) or text other
/// than whitespace: content the tool does not model.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CFBlock {
    pub start: i64,
    pub end: i64,
    pub tag: ooxml_xmlscan::Token,
    pub sqref: String,
    pub areas: Vec<SheetBox>,
    pub areas_ok: bool,
    pub pivot: bool,
    pub opaque: bool,
    pub rules: Vec<CFRule>,
}

/// CFRule is one <cfRule>, its attributes decoded. An absent string
/// attribute is ""; an absent boolean is its schema default (false, but
/// aboveAverage true); Has* say whether an integer attribute is stored,
/// and Bad that one of them does not parse (the rule's value cannot be
/// derived).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CFRule {
    /// Start and End are the element's byte span; Tag is its start tag.
    pub start: i64,
    pub end: i64,
    pub tag: ooxml_xmlscan::Token,
    /// Type, Operator, Text and TimePeriod are as stored.
    pub type_: String,
    pub operator: String,
    pub text: String,
    pub time_period: String,
    /// Priority, DxfID, Rank and StdDev are the integer attributes.
    pub priority: i64,
    pub dxf_id: i64,
    pub rank: i64,
    pub std_dev: i64,
    pub has_priority: bool,
    pub has_dxf: bool,
    pub has_rank: bool,
    pub has_std_dev: bool,
    pub stop_if_true: bool,
    pub above_average: bool,
    pub percent: bool,
    pub bottom: bool,
    pub equal_average: bool,
    pub bad: bool,
    /// Formulas are the formula children's texts as stored (decoded,
    /// CDATA unwrapped), in order.
    pub formulas: Vec<String>,
    /// Visual is the local name of a colorScale, dataBar or iconSet
    /// child ("" for none).
    pub visual: String,
    /// Opaque is true when the rule holds a child other than formula and
    /// its visual child (an extLst linking an x14 rule, for one), a
    /// formula holding markup, or a second visual child.
    pub opaque: bool,
}

/// ReadConditionalFormats reads xml, a run of <conditionalFormatting>
/// elements (any prefix) with only whitespace and comments between them,
/// as edit.Sheet.Element gives them or one span the Index recorded.
/// Spans are offsets into xml. "" is no block. Errors: xml xmlscan cannot
/// lex, an element other than conditionalFormatting, text other than
/// whitespace between them, a block without sqref, a cfRule without
/// type. A child the tool does not model is not an error (Opaque).
pub fn read_conditional_formats(xml: &str) -> std::result::Result<Vec<CFBlock>, gostd::Error> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < xml.len() as i64 {
        let t = xmlscan::next(xml, i)?;
        match t.kind {
            Kind::Comment | Kind::PI => i = t.end,
            Kind::Text => {
                if !strings::trim_space(sub(xml, t.start, t.end)).is_empty() {
                    return Err(new_error(
                        "sheet: text between conditionalFormatting elements",
                    ));
                }
                i = t.end;
            }
            Kind::StartTag | Kind::EmptyTag => {
                if t.local(xml) != "conditionalFormatting" {
                    return Err(errorf!(
                        "sheet: unexpected element {} among conditionalFormatting",
                        q(t.name(xml))
                    ));
                }
                let b = cf_block_of(xml, t)?;
                i = b.end;
                out.push(b);
            }
            _ => return Err(new_error("sheet: unexpected conditionalFormatting content")),
        }
    }
    Ok(out)
}

/// cfBlockOf reads the conditionalFormatting element whose start tag is
/// t. It is part of ReadConditionalFormats.
pub(crate) fn cf_block_of(xml: &str, t: Token) -> std::result::Result<CFBlock, gostd::Error> {
    let mut b = CFBlock {
        start: t.start,
        end: t.end,
        tag: t,
        ..Default::default()
    };
    let Some(sq) = xmlscan::find_attr(xml, t, "sqref") else {
        return Err(new_error("sheet: conditionalFormatting without sqref"));
    };
    b.sqref = sq.value(xml).into_owned();
    if let Some(areas) = sqref_boxes(&b.sqref) {
        (b.areas, b.areas_ok) = (areas, true);
    }
    if let Some(p) = xmlscan::find_attr(xml, t, "pivot") {
        b.pivot = xlsx_sml::is_true(&p.value(xml));
    }
    if t.kind == Kind::EmptyTag {
        return Ok(b);
    }
    let (_, end) = xmlscan::element_end(xml, t)?;
    b.end = end;
    let mut i = t.end;
    while i < end {
        let c = xmlscan::next(xml, i)?;
        i = c.end;
        match c.kind {
            Kind::StartTag | Kind::EmptyTag => {
                if c.local(xml) != "cfRule" {
                    b.opaque = true;
                    i = tag_element_end(xml, c)?;
                    continue;
                }
                let r = cf_rule_of(xml, c)?;
                i = r.end;
                b.rules.push(r);
            }
            Kind::Text => {
                if !strings::trim_space(sub(xml, c.start, c.end)).is_empty() {
                    b.opaque = true;
                }
            }
            // Comments, and the block's own end tag.
            _ => {}
        }
    }
    Ok(b)
}

/// cfRuleOf reads the cfRule element whose start tag is t: its
/// attributes, its formula texts and its visual child.
pub(crate) fn cf_rule_of(xml: &str, t: Token) -> std::result::Result<CFRule, gostd::Error> {
    let mut r = CFRule {
        start: t.start,
        end: t.end,
        tag: t,
        above_average: true,
        ..Default::default()
    };
    if xmlscan::find_attr(xml, t, "type").is_none() {
        return Err(new_error("sheet: cfRule without type"));
    }
    fn num(v: &str, dst: &mut i64, has: &mut bool, bad: &mut bool) {
        match strconv::parse_int(strings::trim_space(v), 10, 32) {
            Ok(n) => (*dst, *has) = (n, true),
            Err(_) => *bad = true,
        }
    }
    for a in xmlscan::attrs(xml, t) {
        let val = a.value(xml);
        match a.name(xml) {
            "type" => r.type_ = val.into_owned(),
            "operator" => r.operator = val.into_owned(),
            "text" => r.text = val.into_owned(),
            "timePeriod" => r.time_period = val.into_owned(),
            "priority" => num(&val, &mut r.priority, &mut r.has_priority, &mut r.bad),
            "dxfId" => num(&val, &mut r.dxf_id, &mut r.has_dxf, &mut r.bad),
            "rank" => num(&val, &mut r.rank, &mut r.has_rank, &mut r.bad),
            "stdDev" => num(&val, &mut r.std_dev, &mut r.has_std_dev, &mut r.bad),
            "stopIfTrue" => r.stop_if_true = xlsx_sml::is_true(&val),
            "aboveAverage" => r.above_average = xlsx_sml::is_true(&val),
            "percent" => r.percent = xlsx_sml::is_true(&val),
            "bottom" => r.bottom = xlsx_sml::is_true(&val),
            "equalAverage" => r.equal_average = xlsx_sml::is_true(&val),
            _ => {}
        }
    }
    if t.kind == Kind::EmptyTag {
        return Ok(r);
    }
    let (_, end) = xmlscan::element_end(xml, t)?;
    r.end = end;
    let mut i = t.end;
    while i < end {
        let c = xmlscan::next(xml, i)?;
        i = c.end;
        match c.kind {
            Kind::StartTag | Kind::EmptyTag => {
                let cend = tag_element_end(xml, c)?;
                i = cend;
                match c.local(xml) {
                    "formula" => {
                        let text = element_text(xml, c, cend);
                        if text.is_none() {
                            r.opaque = true;
                        }
                        r.formulas.push(text.unwrap_or_default());
                    }
                    local @ ("colorScale" | "dataBar" | "iconSet") => {
                        if !r.visual.is_empty() {
                            r.opaque = true;
                        }
                        r.visual = local.to_string();
                    }
                    _ => r.opaque = true,
                }
            }
            Kind::Text => {
                if !strings::trim_space(sub(xml, c.start, c.end)).is_empty() {
                    r.opaque = true;
                }
            }
            _ => {}
        }
    }
    Ok(r)
}

impl Index {
    /// ConditionalFormatSpans returns the byte spans in the scanned text of
    /// the worksheet's top-level conditionalFormatting elements, in document
    /// order (all of them with SkimAfterBand too).
    pub fn conditional_format_spans(&self) -> Vec<[i64; 2]> {
        self.cond_formats.borrow().clone()
    }
}

/// X14ConditionalFormatSqrefs returns the sqref texts (decoded, as
/// stored) of the conditional formats of a worksheet's extension list
/// xml (an extLst element as edit.Sheet.Element gives it): each
/// conditionalFormatting inside a conditionalFormattings element of an
/// ext, its sqref child's text (Excel 2010 stores data bars with
/// negative values and text rules whose text is a reference there,
/// x14:conditionalFormatting with xm:sqref). A block without a sqref
/// child is "". Errors: bytes xmlscan cannot lex.
pub fn x14_conditional_format_sqrefs(xml: &str) -> std::result::Result<Vec<String>, gostd::Error> {
    x14_sqrefs(xml, "conditionalFormattings", "conditionalFormatting")
}

/// TextRuleOperator is the operator attribute Excel stores with each
/// text rule type and the blank rules (none): containsText with
/// containsText, notContainsText with notContains, beginsWith and
/// endsWith with their own names (corpus: libreoffice-core
/// sc/qa/unit/data/xlsx/tdf166413.xlsx and apache-poi
/// ConditionalFormattingSamples.xlsx, both written by Microsoft Excel).
pub static TEXT_RULE_OPERATOR: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("beginsWith", "beginsWith"),
            ("containsText", "containsText"),
            ("endsWith", "endsWith"),
            ("notContainsText", "notContains"),
        ])
    });

/// RuleFormula returns the formula text Excel stores for a rule of type
/// typ (a text rule with text, or containsBlanks or notContainsBlanks)
/// whose range's top-left cell is (row, col), relative to that cell as
/// Excel writes it; false for another type. The forms, each from an
/// Excel-written corpus file:
///   - containsText: NOT(ISERROR(SEARCH("Grain",B3))) (apache-poi
///     ConditionalFormattingSamples.xlsx, sheet2, B3:B23);
///   - notContainsText: ISERROR(SEARCH("""ABC""",A2)), beginsWith:
///     LEFT(A3,LEN("""ABC"""))="""ABC""", endsWith:
///     RIGHT(A4,LEN("""ABC"""))="""ABC""" (libreoffice-core
///     tdf166413.xlsx: text "ABC" with its quotes, doubled in the
///     string constant);
///   - notContainsBlanks: LEN(TRIM(D8))>0 (libreoffice-core
///     tdf134769.xlsx, sqref "G17:K17 D8:K8": the top-left cell of the
///     areas' bounds, not of the first area); containsBlanks:
///     LEN(TRIM(A1))=0, its negation (ClosedXML's CFIsBlank.xlsx; no
///     Excel-written containsBlanks rule is in the corpus).
pub fn rule_formula(typ: &str, text: &str, row: i64, col: i64) -> Option<String> {
    let cell = formula_cell(row, col);
    let lit = format!("\"{}\"", text.replace('"', "\"\""));
    Some(match typ {
        "containsText" => format!("NOT(ISERROR(SEARCH({lit},{cell})))"),
        "notContainsText" => format!("ISERROR(SEARCH({lit},{cell}))"),
        "beginsWith" => format!("LEFT({cell},LEN({lit}))={lit}"),
        "endsWith" => format!("RIGHT({cell},LEN({lit}))={lit}"),
        "containsBlanks" => format!("LEN(TRIM({cell}))=0"),
        "notContainsBlanks" => format!("LEN(TRIM({cell}))>0"),
        _ => return None,
    })
}

/// formulaCell is the relative A1 reference of (row, col).
pub(crate) fn formula_cell(row: i64, col: i64) -> String {
    xlsx_formula::column_name(col) + &row.to_string()
}

/// TopLeft returns the top-left cell of the bounds of areas (the
/// smallest row and the smallest column of any area), the cell a
/// conditional format's formulas are relative to; (1, 1) for none.
pub fn top_left(areas: &[SheetBox]) -> (i64, i64) {
    let row = areas.iter().map(|a| a.r1).min().unwrap_or(1);
    let col = areas.iter().map(|a| a.c1).min().unwrap_or(1);
    (row, col)
}

/// RuleView is a cfRule as read shows it and a plan writes it, without
/// its dxf: Type, and Operator for a cellIs rule, in snake_case
/// (ShownEnum); Formulas "=" and formula.Display of each stored text
/// (cellIs and expression rules); Text (the text rules); Rank, Percent
/// and Bottom (top10); AboveAverage (false only: nil is the schema's
/// true), EqualAverage and StdDev (aboveAverage); StopIfTrue; Priority.
/// HasDxf and DxfID are the rule's dxfId. Two rules that show the same
/// view and dxf are the same rule to an agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RuleView {
    pub type_: String,
    pub priority: i64,
    pub operator: String,
    pub formulas: Vec<String>,
    pub text: String,
    pub rank: Option<i64>,
    pub std_dev: Option<i64>,
    pub percent: bool,
    pub bottom: bool,
    pub above_average: Option<bool>,
    pub equal_average: bool,
    pub stop_if_true: bool,
    pub has_dxf: bool,
    pub dxf_id: i64,
}

/// WritableRuleTypes are the cfRule types a plan writes (stored form).
/// The others (colorScale, dataBar, iconSet, timePeriod, containsErrors,
/// notContainsErrors) are read-only: read shows their type and priority
/// only.
pub static WRITABLE_RULE_TYPES: &'static [&'static str] = &[
    "cellIs",
    "expression",
    "containsText",
    "notContainsText",
    "beginsWith",
    "endsWith",
    "containsBlanks",
    "notContainsBlanks",
    "top10",
    "aboveAverage",
    "duplicateValues",
    "uniqueValues",
];

/// ShowRule returns r, a rule of a block whose areas' top-left cell is
/// (row, col) (TopLeft), as read shows it. ok is false when the rule
/// cannot be shown at all: its type or a cellIs operator is not a schema
/// value, it has no priority, or an integer attribute does not parse.
/// readOnly is a reason, "" when a plan can write the rule as shown;
/// otherwise the rule is shown in part (a read-only type: its type,
/// priority, dxf and stopIfTrue) or in full but holds what the tool does
/// not model (markup, or a text or blank rule whose stored formula or
/// operator is not the one Excel writes for it).
pub fn show_rule(r: &CFRule, row: i64, col: i64) -> Option<(RuleView, String)> {
    let typ = shown_enum(CF_TYPE_ENUM, &r.type_)?;
    if r.bad || !r.has_priority {
        return None;
    }
    let mut v = RuleView {
        type_: typ,
        priority: r.priority,
        stop_if_true: r.stop_if_true,
        has_dxf: r.has_dxf,
        dxf_id: r.dxf_id,
        ..Default::default()
    };
    if !WRITABLE_RULE_TYPES.contains(&r.type_.as_str()) {
        let read_only = format!(
            "the settings of a rule of type {} are not shown; it is read-only",
            v.type_
        );
        return Some((v, read_only));
    }
    let mut read_only = "";
    if r.opaque || !r.visual.is_empty() {
        read_only = "the rule holds markup the tool does not model (such as an extension-list link); it is read-only";
    }
    let formulas = || {
        r.formulas
            .iter()
            .map(|f| format!("={}", xlsx_formula::display(f)))
            .collect()
    };
    match r.type_.as_str() {
        "cellIs" => {
            if !r.operator.is_empty() {
                v.operator = shown_enum(CF_OPERATOR_ENUM, &r.operator)?;
            }
            v.formulas = formulas();
        }
        "expression" => v.formulas = formulas(),
        "containsText" | "notContainsText" | "beginsWith" | "endsWith" | "containsBlanks"
        | "notContainsBlanks" => {
            v.text = r.text.clone();
            let want = rule_formula(&r.type_, &r.text, row, col).unwrap_or_default();
            let operator = TEXT_RULE_OPERATOR
                .get(r.type_.as_str())
                .copied()
                .unwrap_or("");
            if (r.formulas.len() != 1 || r.formulas[0] != want || r.operator != operator)
                && read_only.is_empty()
            {
                read_only = "the rule's stored formula or operator is not the one Excel writes for its text and range; it is read-only";
            }
        }
        "top10" => {
            v.rank = r.has_rank.then_some(r.rank);
            (v.percent, v.bottom) = (r.percent, r.bottom);
        }
        "aboveAverage" => {
            if !r.above_average {
                v.above_average = Some(false);
            }
            v.equal_average = r.equal_average;
            v.std_dev = r.has_std_dev.then_some(r.std_dev);
        }
        _ => {}
    }
    Some((v, read_only.to_string()))
}

/// SameRuleView reports whether a and b show the same rule, priorities
/// and dxfs aside.
pub fn same_rule_view(a: &RuleView, b: &RuleView) -> bool {
    a.type_ == b.type_
        && a.operator == b.operator
        && a.formulas == b.formulas
        && a.text == b.text
        && a.rank == b.rank
        && a.std_dev == b.std_dev
        && a.percent == b.percent
        && a.bottom == b.bottom
        && a.above_average == b.above_average
        && a.equal_average == b.equal_average
        && a.stop_if_true == b.stop_if_true
}

/// X14RulePriorities returns the priority of every cfRule element of a
/// worksheet's extension list xml that has one that parses (x14 rules
/// share the sheet's priorities with the main ones). Errors: bytes
/// xmlscan cannot lex.
pub fn x14_rule_priorities(xml: &str) -> std::result::Result<Vec<i64>, gostd::Error> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < xml.len() as i64 {
        let t = xmlscan::next(xml, i)?;
        i = t.end;
        if !t.is_element() || t.local(xml) != "cfRule" {
            continue;
        }
        if let Some(a) = xmlscan::find_attr(xml, t, "priority") {
            if let Ok(n) = strconv::parse_int(strings::trim_space(&a.value(xml)), 10, 32) {
                out.push(n);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read() {
        let r1 = r#"<cfRule type="cellIs" dxfId="2" priority="3" operator="between" stopIfTrue="1"><formula>1</formula><formula><![CDATA[$B$1&"<"]]></formula></cfRule>"#;
        let b1 = &format!(
            r#"<conditionalFormatting sqref="A1:A10 C2">{r1}<cfRule type="top10" priority="4" bottom="1" percent="true" rank="5"/></conditionalFormatting>"#
        );
        let b2 = r#"<x:conditionalFormatting pivot="1" sqref="B1"><x:cfRule type="aboveAverage" priority="1" aboveAverage="0" stdDev="2" equalAverage="1"/></x:conditionalFormatting>"#;
        let b3 = r#"<conditionalFormatting sqref="D1"><cfRule type="dataBar" priority="5"><dataBar><cfvo type="min"/><cfvo type="max"/><color rgb="FF638EC6"/></dataBar><extLst><ext uri="{B025F937-C7B1-47D3-B67F-A62EFF666E3E}"><x14:id>{1}</x14:id></ext></extLst></cfRule><extLst/></conditionalFormatting>"#;
        let b4 = r#"<conditionalFormatting sqref="nope"><cfRule type="containsText" priority="x" text="a &amp; b"/></conditionalFormatting>"#;
        let xml = format!("{b1}\n<!-- c -->{b2}{b3}{b4}");
        let blocks = read_conditional_formats(&xml).unwrap();
        let spans: Vec<_> = blocks.iter().map(|b| sub(&xml, b.start, b.end)).collect();
        assert_eq!(spans, [b1, b2, b3, b4]);
        let a = &blocks[0];
        assert!(a.areas_ok && !a.pivot && !a.opaque && a.rules.len() == 2);
        assert_eq!(
            a.areas,
            [
                SheetBox {
                    r1: 1,
                    c1: 1,
                    r2: 10,
                    c2: 1
                },
                SheetBox {
                    r1: 2,
                    c1: 3,
                    r2: 2,
                    c2: 3
                }
            ]
        );
        let r = &a.rules[0];
        assert_eq!(
            (r.type_.as_str(), r.operator.as_str(), r.dxf_id, r.priority),
            ("cellIs", "between", 2, 3)
        );
        assert!(r.has_dxf && r.stop_if_true && r.above_average && !r.opaque);
        assert_eq!(r.formulas, ["1", r#"$B$1&"<""#]);
        assert_eq!(sub(&xml, r.start, r.end), r1);
        let r = &a.rules[1];
        assert!(
            r.type_ == "top10" && r.bottom && r.percent && r.has_rank && r.rank == 5 && !r.has_dxf
        );
        let b = &blocks[1];
        assert!(
            b.pivot && b.rules.len() == 1 && !b.rules[0].above_average && b.rules[0].equal_average
        );
        assert_eq!(b.rules[0].std_dev, 2);
        let b = &blocks[2];
        assert!(b.opaque && b.rules[0].visual == "dataBar" && b.rules[0].opaque);
        let b = &blocks[3];
        assert!(!b.areas_ok && b.rules[0].bad && b.rules[0].text == "a & b");
        for bad in [
            "<conditionalFormatting>",
            "<conditionalFormatting/>",
            "<dataValidations/>",
            r#"x<conditionalFormatting sqref="A1"/>"#,
            r#"<conditionalFormatting sqref="A1"><cfRule priority="1"/></conditionalFormatting>"#,
        ] {
            assert!(read_conditional_formats(bad).is_err(), "{bad}: no error");
        }
        assert!(read_conditional_formats("").unwrap().is_empty());
    }

    #[test]
    fn rule_formulas() {
        for (typ, text, row, col, want) in [
            (
                "containsText",
                "Grain",
                3,
                2,
                r#"NOT(ISERROR(SEARCH("Grain",B3)))"#,
            ),
            (
                "notContainsText",
                r#""ABC""#,
                2,
                1,
                r#"ISERROR(SEARCH("""ABC""",A2))"#,
            ),
            (
                "beginsWith",
                r#""ABC""#,
                3,
                1,
                r#"LEFT(A3,LEN("""ABC"""))="""ABC""""#,
            ),
            (
                "endsWith",
                r#""ABC""#,
                4,
                1,
                r#"RIGHT(A4,LEN("""ABC"""))="""ABC""""#,
            ),
            ("notContainsBlanks", "", 8, 4, "LEN(TRIM(D8))>0"),
            ("containsBlanks", "", 1, 1, "LEN(TRIM(A1))=0"),
        ] {
            assert_eq!(rule_formula(typ, text, row, col).as_deref(), Some(want));
        }
        assert_eq!(rule_formula("cellIs", "", 1, 1), None);
        let areas = [
            SheetBox {
                r1: 17,
                c1: 7,
                r2: 17,
                c2: 11,
            },
            SheetBox {
                r1: 8,
                c1: 4,
                r2: 8,
                c2: 11,
            },
        ];
        assert_eq!(top_left(&areas), (8, 4));
        assert_eq!(top_left(&[]), (1, 1));
    }

    #[test]
    fn show() {
        let read = |xml: &str| {
            let xml =
                format!(r#"<conditionalFormatting sqref="B3:B9">{xml}</conditionalFormatting>"#);
            read_conditional_formats(&xml)
                .unwrap()
                .remove(0)
                .rules
                .remove(0)
        };
        let view = |type_: &str, priority| RuleView {
            type_: type_.into(),
            priority,
            ..Default::default()
        };
        // The view, and a word of the read-only reason ("" for none).
        for (xml, read_only, want) in [
            (
                r#"<cfRule type="cellIs" priority="1" operator="lessThanOrEqual"><formula>$A$1</formula></cfRule>"#,
                "",
                RuleView {
                    operator: "less_than_or_equal".into(),
                    formulas: vec!["=$A$1".into()],
                    ..view("cell_is", 1)
                },
            ),
            (
                r#"<cfRule type="containsText" dxfId="0" priority="2" operator="containsText" text="ab"><formula>NOT(ISERROR(SEARCH("ab",B3)))</formula></cfRule>"#,
                "",
                RuleView {
                    text: "ab".into(),
                    has_dxf: true,
                    ..view("contains_text", 2)
                },
            ),
            (
                r#"<cfRule type="containsText" priority="2" operator="containsText" text="ab"><formula>NOT(ISERROR(SEARCH("ab",B4)))</formula></cfRule>"#,
                "stored formula",
                RuleView {
                    text: "ab".into(),
                    ..view("contains_text", 2)
                },
            ),
            (
                r#"<cfRule type="aboveAverage" priority="3" aboveAverage="0" stdDev="1"/>"#,
                "",
                RuleView {
                    above_average: Some(false),
                    std_dev: Some(1),
                    ..view("above_average", 3)
                },
            ),
            (
                r#"<cfRule type="iconSet" priority="4" stopIfTrue="1"><iconSet><cfvo type="min"/></iconSet></cfRule>"#,
                "icon_set",
                RuleView {
                    stop_if_true: true,
                    ..view("icon_set", 4)
                },
            ),
            (
                r#"<cfRule type="expression" priority="5"><formula>1</formula><extLst/></cfRule>"#,
                "markup",
                RuleView {
                    formulas: vec!["=1".into()],
                    ..view("expression", 5)
                },
            ),
        ] {
            let (v, reason) = show_rule(&read(xml), 3, 2).unwrap();
            assert_eq!(v, want, "{xml}");
            assert!(
                reason.is_empty() == read_only.is_empty() && reason.contains(read_only),
                "{xml}: {reason}"
            );
        }
        for xml in [
            r#"<cfRule type="fancy" priority="1"/>"#,
            r#"<cfRule type="cellIs" priority="1" operator="about"/>"#,
            r#"<cfRule type="duplicateValues"/>"#,
        ] {
            assert!(show_rule(&read(xml), 3, 2).is_none(), "{xml}");
        }
    }

    #[test]
    fn x14() {
        let ext = concat!(
            r#"<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}"><x14:conditionalFormattings><x14:conditionalFormatting><x14:cfRule type="dataBar" id="{1}"/><xm:sqref>E2:E17</xm:sqref></x14:conditionalFormatting>"#,
            r#"<x14:conditionalFormatting><x14:cfRule type="iconSet" priority="6" id="{2}"/><xm:sqref>A1 B2</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext>"#,
            r#"<ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}"><x14:dataValidations><x14:dataValidation><xm:sqref>Z1</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>"#
        );
        assert_eq!(
            x14_conditional_format_sqrefs(ext).unwrap(),
            ["E2:E17", "A1 B2"]
        );
        assert_eq!(x14_validation_sqrefs(ext).unwrap(), ["Z1"]);
        assert_eq!(x14_rule_priorities(ext).unwrap(), [6]);
    }
}
