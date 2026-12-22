use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeSetValidation is range.set_validation. Its fields are those of
/// an entry of read's validations.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct RangeSetValidation {
    #[tag(json = "at", doc = "The cells the validation covers: Budget!A2:A10, or several areas with the sheet once, Budget!A2:A10 C2 (as read lists it in validations).")]
    pub at: SqrefAddress,
    #[tag(json = "type", doc = "none (any value, for an input message only), whole, decimal, list, date, time, text_length or custom.")]
    pub type_: String,
    #[tag(json = "operator", doc = "For whole, decimal, date, time and text_length: between (the default when left out), not_between, equal, not_equal, less_than, less_than_or_equal, greater_than or greater_than_or_equal.")]
    pub operator: Option<String>,
    #[tag(json = "formula1", doc = "= and a formula: the bound (=0, =Budget!$E$1), a list's source range (=$E$1:$E$4), or custom's test (=A2>B2). References are relative to the first cell of at.", chars = "xml")]
    pub formula1: Option<String>,
    #[tag(json = "formula2", doc = "= and a formula: the upper bound, for between and not_between.", chars = "xml")]
    pub formula2: Option<String>,
    #[tag(json = "items", plan = "optional", doc = "For a list, its choices, instead of formula1: [\"Yes\",\"No\"], stored as Excel stores a typed list.")]
    pub items: Vec<String>,
    #[tag(json = "allow_blank", doc = "true: an empty cell passes (Excel's Ignore blank). Left out: false.")]
    pub allow_blank: Option<bool>,
    #[tag(json = "show_drop_down", doc = "true HIDES a list's in-cell drop-down arrow (OOXML's showDropDown is inverted). Left out: false, the arrow is shown.")]
    pub show_drop_down: Option<bool>,
    #[tag(json = "show_input_message", doc = "true: the prompt is shown when the cell is selected. Left out: false.")]
    pub show_input_message: Option<bool>,
    #[tag(json = "show_error_message", doc = "true: an entry that fails is refused with the error alert. Left out: false, and Excel then accepts any entry.")]
    pub show_error_message: Option<bool>,
    #[tag(json = "prompt", doc = "The input message: {\"title\":..., \"text\":...}.")]
    pub prompt: Option<ValidationInput>,
    #[tag(json = "error", doc = "The error alert: {\"style\": stop, warning or information, \"title\":..., \"text\":...}.")]
    pub error: Option<ValidationError>,
}

impl Spec for RangeSetValidation {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// ValidationInput is a data validation's input message.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ValidationInput {
    #[tag(json = "title", doc = "The message's title.")]
    pub title: Option<String>,
    #[tag(json = "text", doc = "The message.")]
    pub text: Option<String>,
}

/// ValidationError is a data validation's error alert.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ValidationError {
    #[tag(json = "style", doc = "stop (the default when left out), warning or information.")]
    pub style: Option<String>,
    #[tag(json = "title", doc = "The alert's title.")]
    pub title: Option<String>,
    #[tag(json = "text", doc = "The alert's message.")]
    pub text: Option<String>,
}

/// opRangeSetValidation is range.set_validation's entry in the operation table.
// PORT: the Go variable opRangeSetValidation (run_range_set_validation.go:45); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_set_validation() -> OpDef {
    todo!()
}

impl RangeSetValidation {
    /// Run writes one <dataValidation sqref=at> to the sheet's
    /// dataValidations element (created where the schema puts it, count kept
    /// right), replacing every validation whose areas lie inside at's
    /// (ValidationsInside); one crossing at is operation_failed. Writing the
    /// validation read shows (one validation with at's areas and the same
    /// values, SameValidation) is a no-op. A formula equal, as read shows it,
    /// to the stored formula of the validation at at's areas keeps its
    /// stored text; another is stored through formula.Store. When the one
    /// validation inside has at's areas, the attributes it has that a plan
    /// does not set (imeMode, xr:uid) are kept. Cells of an extension-list
    /// (x14) validation in at are operation_failed. Changed: each area.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// spec converts o to the stored values: enumerations through
    /// sheet.StoredEnum, items through sheet.ListFormula, and each formula
    /// that is not old's as read shows it through formula.Store (old nil:
    /// every one). A formula that does not store is invalid_operation at
    /// its field (the rules already validate it).
    pub(crate) fn spec(&self, old: Option<&xlsx_sheet::Validation>) -> std::result::Result<ValidationSpec, gostd::Error> {
        todo!()
    }
}

/// storeValidationFormula returns the stored text of formula f ("=" and
/// a formula; nil is ""): was, the stored text it replaces, when f is
/// "=" and formula.Display of it (a formula read showed is kept as it
/// is, even one Store would write differently), else formula.Store of
/// f's body.
pub(crate) fn store_validation_formula(f: Option<&String>, was: &str, field: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// sheetValidations returns s's dataValidations element as it stands
/// ("" for none) and its validations. One that sheet.ReadValidations
/// cannot read (two elements, a child other than dataValidation, a
/// validation without sqref) makes the op's target unreadable.
pub(crate) fn sheet_validations(s: &xlsx_edit::Sheet) -> std::result::Result<(String, xlsx_sheet::ValidationList), gostd::Error> {
    todo!()
}

/// x14Check refuses at when an extension-list (x14) data validation of
/// s has a cell in it (X14Meets).
pub(crate) fn x14_check(s: &xlsx_edit::Sheet, at: &[xlsx_sheet::SheetBox]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// x14CheckOf refuses at when an extension-list (x14) entry of s that
/// sqrefs lists (sheet.X14ValidationSqrefs,
/// sheet.X14ConditionalFormatSqrefs) has a cell in it (X14Meets; what
/// names the entries). An extension list that cannot be lexed makes the
/// target unreadable.
pub(crate) fn x14_check_of(s: &xlsx_edit::Sheet, at: &[xlsx_sheet::SheetBox], sqrefs: &mut dyn FnMut(&str) -> std::result::Result<Vec<String>, gostd::Error>, what: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// changedAreas reports each area of a as changed.
pub(crate) fn changed_areas(env: &Env, a: &SqrefAddress) {
    todo!()
}

/// derefBool returns *p, or false for nil.
pub(crate) fn deref_bool(p: Option<&bool>) -> bool {
    todo!()
}
