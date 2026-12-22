use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// applyCommand is the grammar and help of pptx apply.
pub(crate) fn apply_command() -> Rc<cli::Command> {
    todo!()
}

/// opsIntro is the text above the generated operation list.
pub(crate) fn ops_intro() -> String {
    todo!()
}

/// opsNotes is the text below it: what the field lists cannot say.
pub(crate) fn ops_notes() -> String {
    todo!()
}

/// opDocs returns documentation for every implemented pptx plan operation.
pub(crate) fn op_docs() -> Vec<cli::OpDoc> {
    todo!()
}

/// opsHelp returns the full pptx operations help text with field notes.
pub(crate) fn ops_help() -> String {
    todo!()
}

/// opHelp returns the help text for one named operation and whether it exists.
pub(crate) fn op_help(name: &str) -> Option<String> {
    todo!()
}

/// runApply applies the parsed plan to the deck and writes its JSON result.
pub(crate) fn run_apply(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// htmlHelp is `pptx help html`.
pub(crate) fn html_help() -> String {
    todo!()
}
