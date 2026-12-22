use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// readStyles returns the working tree of the styles part beside the main
    /// document part (stylesPart), nil when the document has none; fault is
    /// "" unless the document has one that cannot be read, when it says why
    /// (not well formed, as the parser reports it, or without a w:styles
    /// root). Only an operation that must look a style up refuses on the
    /// fault (styleUnreadable); the others go on without the styles.
    pub(crate) fn read_styles(&self) -> (Option<Rc<docx_model::XML>>, String) {
        todo!()
    }
}

/// styleUnreadable is the refusal of an operation that names style id at
/// field when the document's styles cannot be read (fault, readStyles):
/// the style cannot be looked up, so the operation's target is
/// unreadable (rulings R6).
pub(crate) fn style_unreadable(field: &str, id: &str, fault: &str) -> Rejection {
    todo!()
}
