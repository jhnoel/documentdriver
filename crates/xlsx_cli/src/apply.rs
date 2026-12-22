use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// applyHelp is `xlsx help apply`'s body (chunk G19a writes it: the plan
/// envelope, an example, --dry-run, -o, --changed, --recalc, hazards).
pub(crate) fn apply_help() -> String {
    todo!()
}

/// applyResult is the edit result as the contract shapes it (draft §4).
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct ApplyResult {
    #[tag(json = "base")]
    pub base: String,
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
    pub hazards: Vec<plan::Hazard>,
    #[tag(json = "parts")]
    pub parts: Vec<String>,
}

/// runApply is the apply handler (chunk G19a; the hidden --seed and
/// --clock select a deterministic id source): cli.ReadPlan, ops.ParsePlan
/// (its cli.Errors as they are), apply.Run with --dry-run, -o and
/// --recalc (apply.RecalcOptions{} with the binary from DD_SOFFICE, read
/// here and passed in), then the result as docs/xlsx-contract-draft.md §4
/// shapes it: base, new_base, dry_run, saved, aliases, changed (each unit's
/// JSON, or with --changed ids its id string only), deleted, hazards
/// (plan.Hazard), parts (the package part names, with their leading
/// slash, as docx and pptx print them). Output through
/// cli.Marshal and cli.WriteJSON with --pretty.
pub(crate) fn run_apply(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
