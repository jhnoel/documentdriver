use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// exampleShape is the shape the field docs' example addresses name.
// PORT: the Go variable exampleShape (help.go:13); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn example_shape() -> String {
    todo!()
}

/// docExamples replaces the placeholders of the spec doc tags with
/// example addresses in plan form, built by vsd so that no package
/// spells the address grammar itself.
// PORT: the Go variable docExamples (help.go:18); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn doc_examples() -> Rc<()> {
    todo!()
}

/// opsIntro is the text above the generated operation list.
pub(crate) fn ops_intro() -> String {
    todo!()
}

/// opDocs returns documentation for every implemented vsdx plan operation.
pub(crate) fn op_docs() -> Vec<cli::OpDoc> {
    todo!()
}

/// opsHelp is `vsdx help ops`.
pub(crate) fn ops_help() -> String {
    todo!()
}

/// opHelp is `vsdx help <op>`: the summary, fields with their notes,
/// rules and refuses, as xlsx prints them. The refuses (the
/// document-dependent refusals of the op, one per line) are appended
/// after cli.OpHelp, which prints summary, fields and rules.
pub(crate) fn op_help(name: &str) -> Option<String> {
    todo!()
}
