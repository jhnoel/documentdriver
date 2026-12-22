use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// equationTarget resolves an equation address (equations.rs replace and
    /// delete): the paragraph, its current equation N (or its only one when
    /// the address names the paragraph alone), editable only where it stands
    /// directly in the paragraph, and a region over the paragraph. It
    /// returns the paragraph's id and the equation's 1-based number. op
    /// names the operation (bodyParagraph), verb its action in messages.
    pub(crate) fn equation_target(&self, at: &EquationAddress, op: &str, verb: &str) -> std::result::Result<(Rc<ooxml_edit::Handle>, Node, Node, String, i64), gostd::Error> {
        todo!()
    }
}
