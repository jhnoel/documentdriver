use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
    todo!()
}

/// cfBlockOf reads the conditionalFormatting element whose start tag is
/// t. It is part of ReadConditionalFormats.
pub(crate) fn cf_block_of(xml: &str, t: ooxml_xmlscan::Token) -> std::result::Result<CFBlock, gostd::Error> {
    todo!()
}

/// cfRuleOf reads the cfRule element whose start tag is t: its
/// attributes, its formula texts and its visual child.
pub(crate) fn cf_rule_of(xml: &str, t: ooxml_xmlscan::Token) -> std::result::Result<CFRule, gostd::Error> {
    todo!()
}

impl Index {
    /// ConditionalFormatSpans returns the byte spans in the scanned text of
    /// the worksheet's top-level conditionalFormatting elements, in document
    /// order (all of them with SkimAfterBand too).
    pub fn conditional_format_spans(&self) -> Vec<[i64; 2]> {
        todo!()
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
    todo!()
}

/// TextRuleOperator is the operator attribute Excel stores with each
/// text rule type and the blank rules (none): containsText with
/// containsText, notContainsText with notContains, beginsWith and
/// endsWith with their own names (corpus: libreoffice-core
/// sc/qa/unit/data/xlsx/tdf166413.xlsx and apache-poi
/// ConditionalFormattingSamples.xlsx, both written by Microsoft Excel).
pub static TEXT_RULE_OPERATOR: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("beginsWith", "beginsWith"),
    ("containsText", "containsText"),
    ("endsWith", "endsWith"),
    ("notContainsText", "notContains"),
]));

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
    todo!()
}

/// formulaCell is the relative A1 reference of (row, col).
pub(crate) fn formula_cell(row: i64, col: i64) -> String {
    todo!()
}

/// TopLeft returns the top-left cell of the bounds of areas (the
/// smallest row and the smallest column of any area), the cell a
/// conditional format's formulas are relative to; (1, 1) for none.
pub fn top_left(areas: &[SheetBox]) -> (i64, i64) {
    todo!()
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
pub fn show_rule(r: &mut CFRule, row: i64, col: i64) -> Option<(RuleView, String)> {
    todo!()
}

/// SameRuleView reports whether a and b show the same rule, priorities
/// and dxfs aside.
pub fn same_rule_view(a: &RuleView, b: &RuleView) -> bool {
    todo!()
}

/// X14RulePriorities returns the priority of every cfRule element of a
/// worksheet's extension list xml that has one that parses (x14 rules
/// share the sheet's priorities with the main ones). Errors: bytes
/// xmlscan cannot lex.
pub fn x14_rule_priorities(xml: &str) -> std::result::Result<Vec<i64>, gostd::Error> {
    todo!()
}
