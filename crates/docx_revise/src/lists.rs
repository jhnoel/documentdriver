use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ReferencedNumIDs returns the list instances (w:numId values) the given
/// part roots reference (lists.rs referenced_num_ids, over the main
/// document and the package's other WordprocessingML parts but the
/// numbering part).
pub fn referenced_num_ids(roots: &[Node]) -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// Orphaned returns the ids in before that after lacks: list instances a
/// rejection orphaned.
pub fn orphaned(before: &std::collections::BTreeMap<String, bool>, after: &std::collections::BTreeMap<String, bool>) -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// DropOrphanedLists removes from the numbering part (root is its
/// w:numbering) the list instances named in orphaned, and each abstract
/// definition they used that no instance uses any more and no numbering
/// style links (lists.rs drop_orphaned_lists): reject-all takes back the
/// definitions a rejected list change added. It returns how many elements
/// it removed.
pub fn drop_orphaned_lists(h: &ooxml_edit::Handle, root: impl Into<Option<Node>>, orphaned: &std::collections::BTreeMap<String, bool>) -> std::result::Result<i64, gostd::Error> {
    todo!()
}
