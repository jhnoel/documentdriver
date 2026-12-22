use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Scope is what a scoped check reads: the parts a plan changed, by part
/// name. The package (content types, relationships), the workbook part,
/// the styles and the shared strings' item count are always checked:
/// they are small, and an added or removed part, a renamed sheet or an
/// interned style is checked through them. A worksheet, a table or the
/// calcChain is checked only when it is in Parts; a table in Parts puts
/// its owning sheet in scope (a table is checked against its sheet's
/// header cells).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    pub parts: Vec<String>,
    /// Copies maps a part the plan added as a copy (sheet.duplicate's new
    /// worksheet) to the part it copied, by part name. A source that is
    /// itself a copy is followed to the input part it came from. Only
    /// GateScoped reads it: a copy's findings are budgeted by its
    /// source's findings in the input (copyBudget).
    pub copies: std::collections::BTreeMap<String, String>,
}

/// CheckScoped is Check restricted to s: the same findings
/// Check makes, for the parts the scope reads; findings in a worksheet
/// outside the scope are not made, and the sheet is not read. A part in
/// Parts that the output no longer has (deleted) is skipped.
/// TestGateMatchesFullCheck holds it to Check: on every fixture and
/// corpus workbook, CheckScoped with every part in scope has exactly
/// Check's findings, and for any scope its findings in the scoped parts
/// are Check's in those parts.
pub fn check_scoped(data: &[u8], s: &Scope) -> Rc<Findings> {
    todo!()
}

/// GateScoped is the commit gate of an xlsx plan: input and
/// output are checked with the same scope, and an output with a finding
/// the input lacks (Introduced) is refused with a *GateFailure. It
/// returns the output's findings either way (the caller reports those on
/// the changed parts as pre-existing hazards).
///
/// A part in s.Copies is a copy of an input part: the copy may hold
/// each finding its source held in the input, as often as the source
/// held it (with the copy's part in place of the source's). Those are
/// the input's defects carried into the copy, not the tool's (contract
/// §10); more of them, or another kind, is introduced. The input check
/// reads the sources too.
///
/// The output is checked first; when it has no finding in the scope,
/// nothing can be introduced and the input is not checked, so a clean
/// output costs one check. (A narrower input scope, the parts with
/// findings only, would not be sound: a table's duplicate-id and
/// duplicate-name findings depend on which other tables the scope
/// reads.) Cost: the scoped parts of the output, and of the input when
/// the output has findings, streamed (worksheets and shared strings
/// never as trees).
pub fn gate_scoped(input: &[u8], output: &[u8], s: &Scope) -> std::result::Result<Rc<Findings>, gostd::Error> {
    todo!()
}

/// labelCopies sets, for each copy in sources (copy part key to the key
/// of the input part its markup came from), what after's findings in
/// the copy say of their source (Finding.From): the address of the
/// source's sheet as before's workbook lists it (sheet:Budget), or its
/// part name, without the leading slash, when it lists none. A finding
/// the copy carries is the input's, and the agent is told where it came
/// from (rulings C17, C21).
pub(crate) fn label_copies(after: &Findings, before: &Findings, sources: &std::collections::BTreeMap<String, String>) {
    todo!()
}

/// copySources resolves copies (copy part to the part it copied) to
/// part keys, each copy to the first source that is not itself a copy:
/// the input part its markup came from. A copy on a cycle (never made by
/// a plan) has no source and carries nothing.
pub(crate) fn copy_sources(copies: &std::collections::BTreeMap<String, String>) -> std::collections::BTreeMap<String, String> {
    todo!()
}

/// copyBudget returns before with, for each finding of after in a copy
/// (sources: copy part key to source part key), the count before has of
/// that finding in the copy's source: what the copy may hold without
/// introducing anything. Before's own counts in the copy's part (a part
/// the input held under the same name) are not added: the copy's markup
/// is its source's.
pub(crate) fn copy_budget(before: &Rc<Findings>, after: &Findings, sources: &std::collections::BTreeMap<String, String>) -> Rc<Findings> {
    todo!()
}
