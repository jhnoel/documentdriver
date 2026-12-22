use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// isPropertyRecord reports whether n is a property-change record.
pub(crate) fn is_property_record(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// Revisions lists the revisions under scope in the order docxdriver's
/// listing gives them (revisions.rs collect_revisions_in): per story
/// paragraph its content wrappers, its paragraph-mark insertion and
/// deletion, and the property records inside it; then the table rows'
/// insertions and deletions. Records outside paragraphs (table, row, cell
/// and section properties) and cell insertions and deletions are not
/// listed: the listing does not show them and revision_settle cannot
/// address them by id.
pub fn revisions(scope: Node) -> Vec<Node> {
    todo!()
}
