use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeSetConditionalFormat is range.set_conditional_format. Its fields
/// are those of an entry of read's conditional_formats.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct RangeSetConditionalFormat {
    #[tag(json = "at", doc = "The cells the conditional format covers: Budget!B2:B20, or several areas with the sheet once, Budget!B2:B20 D2 (as read lists it in conditional_formats).")]
    pub at: SqrefAddress,
    #[tag(json = "rules", doc = "The rules, in order, as read lists them: [{\"type\":\"cell_is\",\"operator\":\"greater_than\",\"formulas\":[\"=100\"],\"dxf\":{\"fill\":\"FFC7CE\",\"color\":\"9C0006\"}}]. A rule has type (cell_is, expression, contains_text, not_contains_text, begins_with, ends_with, contains_blanks, not_contains_blanks, top10, above_average, duplicate_values, unique_values), and as its type takes them operator (cell_is), formulas (= and a formula: cell_is's one or two values, expression's test, relative to the top-left cell of at), text (the text rules, matched without regard to case), rank, percent, bottom (top10), above_average (false: below), equal_average, std_dev (above_average); and priority (unique on the sheet, 1 first; left out: the replaced rule's at the same place, else after the sheet's last), dxf ({bold, italic, underline, color, fill, border, border_color} as range.format takes them; false turns a font property off), stop_if_true.")]
    pub rules: Vec<CondRule>,
}

impl Spec for RangeSetConditionalFormat {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// CondRule is one rule of a conditional format.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct CondRule {
    #[tag(json = "type", doc = "cell_is, expression, contains_text, not_contains_text, begins_with, ends_with, contains_blanks, not_contains_blanks, top10, above_average, duplicate_values or unique_values (color_scale, data_bar, icon_set, time_period, contains_errors and not_contains_errors are read-only).")]
    pub type_: String,
    #[tag(json = "priority", doc = "The rule's precedence on the sheet, 1 first; unique on the sheet. It names the conditional format read lists it in: a priority of a rule of one block at the same areas replaces that block alone. Left out: the replaced rule's at the same place in the same areas, else after the sheet's last.")]
    pub priority: Option<i64>,
    #[tag(json = "operator", doc = "For cell_is: less_than, less_than_or_equal, equal, not_equal, greater_than_or_equal, greater_than, between or not_between.")]
    pub operator: Option<String>,
    #[tag(json = "formulas", plan = "optional", doc = "= and a formula: cell_is's value (two for between and not_between), expression's test (=$A2>B2). References are relative to the top-left cell of at.", chars = "xml")]
    pub formulas: Vec<String>,
    #[tag(json = "text", doc = "For contains_text, not_contains_text, begins_with and ends_with: the text, matched without regard to case.")]
    pub text: Option<String>,
    #[tag(json = "rank", doc = "For top10: how many items (1 to 1000), or with percent the percentage (1 to 100).")]
    pub rank: Option<i64>,
    #[tag(json = "percent", doc = "For top10: rank is a percentage.")]
    pub percent: Option<bool>,
    #[tag(json = "bottom", doc = "For top10: the lowest instead of the highest.")]
    pub bottom: Option<bool>,
    #[tag(json = "above_average", doc = "For above_average: false selects the values below the average. Left out: above.")]
    pub above_average: Option<bool>,
    #[tag(json = "equal_average", doc = "For above_average: the average itself is included.")]
    pub equal_average: Option<bool>,
    #[tag(json = "std_dev", doc = "For above_average: 1 to 3 standard deviations above (or below) the average.")]
    pub std_dev: Option<i64>,
    #[tag(json = "dxf", doc = "The format the rule applies: {\"bold\", \"italic\", \"underline\", \"color\", \"fill\", \"border\", \"border_color\"} as range.format takes them; false turns a font property off.")]
    pub dxf: Option<CondDxf>,
    #[tag(json = "stop_if_true", doc = "true: rules after this one are not applied to a cell it matches.")]
    pub stop_if_true: Option<bool>,
}

/// CondDxf is a rule's differential format: range.format's font, fill
/// and border fields.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CondDxf {
    #[tag(json = "bold", doc = "Bold on (true) or off (false).")]
    pub bold: Option<bool>,
    #[tag(json = "italic", doc = "Italic on or off.")]
    pub italic: Option<bool>,
    #[tag(json = "underline", doc = "Single underline on or off.")]
    pub underline: Option<bool>,
    #[tag(json = "color", doc = "Font colour, RRGGBB.")]
    pub color: Option<String>,
    #[tag(json = "fill", doc = "Solid fill colour, RRGGBB.")]
    pub fill: Option<String>,
    #[tag(json = "border", doc = "Line style of all four edges (thin, medium, dashed, ...).")]
    pub border: Option<String>,
    #[tag(json = "border_color", doc = "Edge colour, RRGGBB; with border.")]
    pub border_color: Option<String>,
}

/// opRangeSetConditionalFormat is range.set_conditional_format's entry
/// in the operation table.
// PORT: the Go variable opRangeSetConditionalFormat (run_range_set_conditional_format.go:57); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_set_conditional_format() -> OpDef {
    todo!()
}

impl RangeSetConditionalFormat {
    /// Run writes one <conditionalFormatting sqref=at> holding the plan's
    /// rules. An entry whose rules give a priority of a rule of exactly one
    /// block at at's areas (NamedCondBlocks: read shows each rule's
    /// priority, so an entry read lists names its block) replaces that
    /// block alone, where it is; every other block, at the same areas,
    /// inside at or crossing it, stays as it is. Otherwise it replaces every
    /// block whose areas lie inside at's (CondFormatsInside; one crossing at
    /// is operation_failed), placed where the first replaced one was (or
    /// after the sheet's last). Several blocks named is operation_failed at
    /// rules, unless the entry is one of them as it is. A rule that shows as
    /// the rule at the same place of the replaced block at at's areas
    /// (sheet.SameRuleView, the same priority when given and the same dxf as
    /// cellfmt.OfDxf shows it) keeps its bytes; when every rule does and no
    /// other block is replaced, nothing is written. A kept rule is not held
    /// to the bounds the op sets on a new one (unkeptBounds,
    /// unkeptPriorities), so what read shows of a stored rule is taken back.
    /// A new rule's dxf is a dxfs entry with its bytes (reused when one
    /// exists); its formulas are stored through formula.Store unless equal,
    /// as read shows them, to the replaced rule's; a text or blank rule's
    /// formula is the one Excel stores for it (sheet.RuleFormula).
    /// Priorities: AssignPriorities. Changed: each area.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// givenPriorities returns the priorities o's rules give, in order.
    pub(crate) fn given_priorities(&self) -> Vec<i64> {
        todo!()
    }

    /// keptRules reports, for each of o's rules, whether it keeps the rule
    /// at the same index of b, a block at o's areas whose top-left cell is
    /// (row, col) (CondRule.keeps), and whether o is b as it is: as many
    /// rules, each kept.
    pub(crate) fn kept_rules(&self, b: &xlsx_sheet::CFBlock, row: i64, col: i64, dx: &mut DxfLookup) -> Option<Vec<bool>> {
        todo!()
    }

    /// unkeptBounds refuses a rule the op writes (one not kept as stored)
    /// with a formula count its type and operator do not take, or a formula
    /// that is not = and a valid formula: invalid_operation at rules, as the
    /// rules checked without the document refuse what they can see. A kept
    /// rule is exempt: read shows a stored rule's formulas as they are
    /// (ClosedXML writes cell_is rules with extra formulas, some empty).
    pub(crate) fn unkept_bounds(&self, kept: &[bool]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// unkeptPriorities refuses a priority the plan gives two of o's rules
    /// unless each keeps the priority its replaced rule had (own): a block
    /// whose rules already share a priority is taken back as read shows it.
    /// invalid_operation at rules, as the rule checked without the document.
    pub(crate) fn unkept_priorities(&self, own: &[bool]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl CondRule {
    /// keeps reports whether r writes old, a rule of a block whose areas'
    /// top-left cell is (row, col), as it is: it shows the same
    /// (sheet.ShowRule, sheet.SameRuleView), with the same priority when r
    /// gives one and the same dxf as read shows it.
    pub(crate) fn keeps(&self, old: &xlsx_sheet::CFRule, row: i64, col: i64, dx: &mut DxfLookup) -> bool {
        todo!()
    }

    /// view is r as sheet.RuleView shows a rule (its priority and dxf
    /// aside).
    pub(crate) fn view(&self) -> xlsx_sheet::RuleView {
        todo!()
    }
}

impl CondDxf {
    /// format is d in range.format's fields as cellfmt shows them; the zero
    /// Format for nil.
    pub(crate) fn format(&self) -> xlsx_cellfmt::Format {
        todo!()
    }
}

/// upper returns *p in upper case, nil for nil (RRGGBB colours compare
/// as cellfmt shows them).
pub(crate) fn upper(p: Option<&String>) -> Option<String> {
    todo!()
}

impl CondRule {
    /// stored converts r, rule i of the plan, to its stored form at
    /// priority: the type and operator through sheet.StoredEnum, formulas
    /// through storeValidationFormula (was the replaced rule's stored
    /// texts), a text or blank rule's formula from sheet.RuleFormula at
    /// (row, col), the dxf through edit.Styles.WithDxf. oldDxf, when not
    /// -1, is the replaced rule's dxf, which shows as r's: the rule keeps
    /// it (as a kept rule keeps its bytes), so that changing a rule's
    /// other settings leaves the styles part alone.
    pub(crate) fn stored(&self, i: i64, priority: i64, was: &[String], old_dxf: i64, row: i64, col: i64, env: &Env) -> std::result::Result<xlsx_sheet::CFRule, gostd::Error> {
        todo!()
    }
}

/// replacedWritable refuses replacing a rule the tool cannot write back:
/// every rule of the blocks inside at that the new block does not keep
/// (kept, for the block old at at's areas) must show in full
/// (sheet.ShowRule without a read-only reason).
pub(crate) fn replaced_writable(blocks: &[xlsx_sheet::CFBlock], inside: &[i64], old: i64, kept: &[bool], sheet_name: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// dxfLookup shows dxfs entries for comparison, opening the styles part
/// on first use; an entry it cannot find (or a workbook without a
/// readable styles part) shows as nothing.
#[derive(Clone)]
pub(crate) struct DxfLookup {
    pub(crate) env: Rc<Env>,
    pub(crate) st: Option<Rc<xlsx_edit::Styles>>,
    pub(crate) err: Option<gostd::Error>,
}

impl DxfLookup {
    /// shown returns dxfs entry id as cellfmt.OfDxf shows it.
    pub(crate) fn shown(&mut self, id: i64) -> xlsx_cellfmt::Format {
        todo!()
    }
}

/// sheetCondFormats returns s's conditionalFormatting elements as they
/// stand ("" for none) and their blocks. Bytes sheet.ReadConditionalFormats
/// cannot read make the op's target unreadable.
pub(crate) fn sheet_cond_formats(s: &xlsx_edit::Sheet) -> std::result::Result<(String, Vec<xlsx_sheet::CFBlock>), gostd::Error> {
    todo!()
}

/// x14Priorities returns the priorities of s's extension-list (x14)
/// rules (sheet.X14RulePriorities); an extension list that cannot be
/// lexed makes the target unreadable.
pub(crate) fn x14_priorities(s: &xlsx_edit::Sheet) -> std::result::Result<Vec<i64>, gostd::Error> {
    todo!()
}
