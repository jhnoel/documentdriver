use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl PropSetSpec {
    /// Run sets a shape data row's value: it checks the row exists and is
    /// not data-linked, encodes the plan value by the row's type, and
    /// writes it through the edit layer when its Value formula is a
    /// constant. A value equal to what read shows writes nothing, whether
    /// the row is local or inherited from the master (chunk CC8) and
    /// whatever its formula. Changed: the
    /// row's address, or nothing for such a no-op.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// propEffectiveText returns the effective stored Value text of the
/// row rowName on the shape at shapeAddr (the shape's own sheet from
/// the working tree, then its master), or "" when no sheet stores a
/// Value. Chunk CC8.
pub(crate) fn prop_effective_text(ws: &vsdx_edit::Workspace, shape_addr: &str, row_name: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// propValueEqual reports whether the plan value value equals the
/// stored text stored as read shows it for a row of typeName: a
/// string by text, a number by value, a boolean by value and a date
/// by its stored text. A stored value that does not parse as its
/// type is never equal. Chunk CC8.
pub(crate) fn prop_value_equal(type_name: &str, stored: &str, value: &dyn std::any::Any) -> bool {
    todo!()
}
