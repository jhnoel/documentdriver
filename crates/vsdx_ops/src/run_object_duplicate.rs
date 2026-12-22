use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl ObjectDuplicateSpec {
    /// Run implements object.duplicate: it resolves at through aliases,
    /// refuses what the op's refusals list (stencils; a container, list,
    /// callout or member of one, an OLE object or ink, anywhere in the
    /// copied subtree; a sub-shape a master instance inherits), copies the
    /// shape with everything nested in it just after the original
    /// (edit.DuplicateShape: new IDs, references and glue inside the copy
    /// renumbered, glue to outside shapes dropped from the copy's ends),
    /// then moves the copy by dx, dy through object.move when either is
    /// not 0. The alias names the copy; changed lists the copy and then
    /// every shape copied inside it, in document order. A missing shape is
    /// not_found at at.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, src: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// duplicateSubtreeRefusal reports the refusal of copying the shape at
/// addr: a shape nested in it whose ID does not parse
/// (unreadable_target: the op cannot number the copy), or the shape or
/// any shape nested in it is a container, list or
/// callout or a member of one (shapeRefusal with members), or an OLE
/// object or ink (a Foreign shape whose ForeignData is not a picture).
/// A shape or page that cannot be found gives nil, so the edit layer's
/// own error for the target stands.
pub(crate) fn duplicate_subtree_refusal(ws: &vsdx_edit::Workspace, addr: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// isPictureForeign reports whether the Foreign shape node holds a
/// picture: a ForeignData of a bitmap or metafile ForeignType with a
/// Rel, as read's picture kind is decided.
pub(crate) fn is_picture_foreign(node: Node) -> bool {
    todo!()
}

/// duplicateEditError maps an edit.DuplicateShape failure: a missing
/// shape is not_found at at, an unreadable page stays
/// unreadable_target, a page with no free shape ID stays as it is (apply
/// refuses it at the op), the copy's refusals (a shared ID, a formula
/// naming a shape by name, glue the copy cannot drop) are
/// operation_failed at at, anything else internal.
pub(crate) fn duplicate_edit_error(err: &gostd::Error, addr: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
