use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// copyPairs returns, for the page parts among parts, every Shape the
/// plan made as a copy (object.duplicate) that is still in the page,
/// mapped to the shape of the input it was copied from: the edit core's
/// provenance (SourceOf), followed through copies of copies to an
/// element the plan did not create. The gate budgets a copy's findings
/// by its source's in the input (ruling C17).
///
/// The source is taken to be in the copy's part: the core copies a
/// shape only within its page (edit.DuplicateShape), and a source a
/// later operation deleted is no longer in any tree to say otherwise.
/// A copy whose source is a shape the plan created fresh, or whose
/// source or own ID does not parse, is left out, so its findings are
/// judged as the tool's own.
pub(crate) fn copy_pairs(ws: &vsdx_edit::Workspace, parts: &[String]) -> std::result::Result<std::collections::BTreeMap<vsdx_integrity::ShapeRef, vsdx_integrity::ShapeRef>, gostd::Error> {
    todo!()
}

/// inputSource returns the element of the input that n was copied from,
/// following copies of copies, or nil when n is not a copy or its chain
/// ends at an element the plan created fresh. The walk stops at a
/// repeated element, so a cycle (never recorded by the core) gives nil.
pub(crate) fn input_source(ws: &vsdx_edit::Workspace, n: Node) -> Option<Node> {
    todo!()
}

/// shapeID returns the ID attribute of Shape element n, or false when n
/// is nil or the ID is absent or not a 32-bit unsigned number.
pub(crate) fn shape_id(n: impl Into<Option<Node>>) -> Option<u32> {
    todo!()
}

/// carriedHazards returns the hazards of the findings carried into
/// copies: each on the copy's output address, new (the output has an
/// occurrence the input did not; ruling C21), its detail the finding's
/// ending with the input shape it was copied from.
pub(crate) fn carried_hazards(carried: &[vsdx_integrity::Carried]) -> Vec<plan::Hazard> {
    todo!()
}

/// copiedFrom returns the detail suffix of a hazard on a copy whose
/// source has the same kind in the input (ruling C21).
pub(crate) fn copied_from(source: &str) -> String {
    todo!()
}

/// copyOrigin is where a copy came from: the page address it and its
/// source are on, and the source's shape ID in the input.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CopyOrigin {
    pub(crate) page: String,
    pub(crate) source: u32,
}

/// copyOrigins returns, for each copy of copies (copyPairs), its output
/// address mapped to its origin. A copy on a part that is not a page of
/// the drawing is left out.
pub(crate) fn copy_origins(ws: &vsdx_edit::Workspace, copies: &std::collections::BTreeMap<vsdx_integrity::ShapeRef, vsdx_integrity::ShapeRef>) -> std::collections::BTreeMap<String, CopyOrigin> {
    todo!()
}

/// pageAddrs maps each page part of the drawing (by opc.PartKey) to the
/// page's address as read gives it: its ID, with ~n for the n-th page
/// sharing that ID.
pub(crate) fn page_addrs(ws: &vsdx_edit::Workspace) -> std::collections::BTreeMap<String, String> {
    todo!()
}

/// createdShapes returns the output address of every Shape the plan
/// made, fresh or as a copy, on the pages among parts (the edit core's
/// Made: an input shape moved into a group the plan made is not one), so
/// that plan.MarkNew marks every hazard on them new, even where a shape
/// the plan deleted had that kind at the same address (ruling C21). As
/// for copies, the address takes the shape's first occurrence of its ID
/// on the page; the plan gives a shape it makes an ID the page does not
/// hold.
pub(crate) fn created_shapes(ws: &vsdx_edit::Workspace, parts: &[String]) -> std::result::Result<std::collections::BTreeMap<String, bool>, gostd::Error> {
    todo!()
}

/// markCopies applies ruling C21's detail to the read-model hazards of
/// the output: a hazard on a copy (origins, by output address) whose
/// source has the same kind in the input (input, as read shows it) ends
/// its detail by naming that source. Whether the hazard is new is
/// plan.MarkNew's, from the created shapes (createdShapes), copies
/// included: one rule.
pub(crate) fn mark_copies(hazards: &mut [plan::Hazard], input: &[plan::Hazard], origins: &std::collections::BTreeMap<String, CopyOrigin>) {
    todo!()
}

/// sourceHazard returns the address of the input hazard of kind on
/// o's source shape, or "" when the source has no hazard of that kind.
pub(crate) fn source_hazard(input: &[plan::Hazard], kind: &str, o: &CopyOrigin) -> String {
    todo!()
}
