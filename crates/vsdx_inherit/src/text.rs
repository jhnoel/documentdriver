use crate::*;
use ooxml_tree::Node;

impl Resolver {
    /// Text returns the Text element s shows and its origin: its own, or its
    /// master shape's when it has none (format notes section 4). nil when
    /// neither has one. Chunk H3.
    pub fn text(&self, s: Option<&Shape>) -> (Option<Node>, Origin) {
        if let Some(node) = text_child(s) {
            return (Some(node), LOCAL.to_string());
        }
        if let Some(node) = text_child(self.master_shape(s).as_deref()) {
            return (Some(node), MASTER.to_string());
        }
        (None, String::new())
    }
}

/// textChild returns the direct Text child of the shape's node, or nil
/// when the shape has no sheet, no node or no Text child. Chunk H3.
pub(crate) fn text_child(s: Option<&Shape>) -> Option<Node> {
    let node = s?.sheet.borrow().as_ref()?.node?;
    node.elements_seq().find(|child| child.local() == vsdx_vsd::ELEM_TEXT)
}
