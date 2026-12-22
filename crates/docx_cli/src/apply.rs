use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// applyCommand is the grammar and help of docx apply.
pub(crate) fn apply_command() -> Rc<cli::Command> {
    todo!()
}

/// opsIntro returns the text above the generated operation list.
pub(crate) fn ops_intro() -> String {
    todo!()
}

/// opDocs returns documentation for every docx plan operation.
pub(crate) fn op_docs() -> Vec<cli::OpDoc> {
    todo!()
}

/// typeName names a field's type for the reference: the plan's own types
/// by what they hold.
pub(crate) fn type_name(t: &'static str) -> String {
    todo!()
}

/// opsHelp returns the full operations help text.
pub(crate) fn ops_help() -> String {
    todo!()
}

/// opHelp returns the help text for one named operation and whether it exists.
pub(crate) fn op_help(name: &str) -> Option<String> {
    todo!()
}

/// htmlHelp is `docx help html`.
pub(crate) fn html_help() -> String {
    todo!()
}

/// applyResult is the edit result as the contract shapes it (section 4).
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct ApplyResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "author,omitempty")]
    pub author: String,
    #[tag(json = "change_mode")]
    pub change_mode: String,
    #[tag(json = "new_base,omitempty")]
    pub new_base: String,
    #[tag(json = "dry_run")]
    pub dry_run: bool,
    #[tag(json = "saved,omitempty")]
    pub saved: String,
    #[tag(json = "aliases")]
    pub aliases: std::collections::BTreeMap<String, String>,
    #[tag(json = "changed")]
    pub changed: Vec<gostd::json::Value>,
    #[tag(json = "deleted")]
    pub deleted: Vec<String>,
    #[tag(json = "hazards")]
    pub hazards: Vec<Hazard>,
    #[tag(json = "parts")]
    pub parts: Vec<String>,
    #[tag(json = "unchanged")]
    pub unchanged: Unchanged,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct Hazard {
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "detail")]
    pub detail: String,
    #[tag(json = "new")]
    pub new: bool,
}

/// contractCodes maps the pipeline's own diagnostic codes onto the
/// contract's; a code that is already the contract's passes through.
pub(crate) static CONTRACT_CODES: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("integrity_regression", "invalid_output"),
    ("invalid_now", "usage"),
    ("paragraph_id_allocation", "invalid_document"),
    ("paragraph_id_repair", "invalid_document"),
    ("source_invalid", "invalid_document"),
    ("source_mismatch", "stale_base"),
]));

pub(crate) static CONTRACT_SET: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("ambiguous", true),
    ("internal", true),
    ("invalid_document", true),
    ("invalid_operation", true),
    ("invalid_output", true),
    ("invalid_plan", true),
    ("not_found", true),
    ("operation_failed", true),
    ("refused_in_mode", true),
    ("stale_base", true),
    ("unreadable_target", true),
    ("usage", true),
]));

/// refusal turns a rejected run's diagnostic into the contract's error.
pub(crate) fn refusal(d: &docx_apply::Diagnostic) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// runApply applies the parsed plan to the document and writes its JSON result.
pub(crate) fn run_apply(p: &cli::Parsed, stdout: &mut dyn std::io::Write, ropt: &docx_read::Options) -> std::result::Result<(), gostd::Error> {
    todo!()
}
