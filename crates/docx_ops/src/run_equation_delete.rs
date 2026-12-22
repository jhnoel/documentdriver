use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DeleteEquation is equation.delete (docxdriver's delete_equation).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct DeleteEquation {
    #[tag(json = "at")]
    pub at: EquationAddress,
}

impl Spec for DeleteEquation {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opEquationDelete is equation.delete's entry in the operation table.
// PORT: the Go variable opEquationDelete (run_equation_delete.go:18); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_equation_delete() -> OpDef {
    todo!()
}

impl DeleteEquation {
    /// Run deletes an equation that stands directly in its paragraph
    /// (equations.rs delete): the author's w:del around it in track mode,
    /// removed in direct mode (the Reviser accepts the deletion). An equation
    /// that is all its paragraph holds takes the paragraph with it, as
    /// paragraph.delete of that paragraph does (soleContent): the equation's
    /// w:del alone leaves an empty paragraph when the deletion is accepted.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// soleContent reports whether equation eq is all that paragraph p holds
/// (its only element besides its properties) and p is a paragraph
/// paragraph.delete takes: a top-level paragraph of the body, a header
/// or a footer. Then equation.delete deletes the paragraph. A paragraph
/// with any other content, or one in a table cell, a text box or a note,
/// keeps its paragraph.
pub(crate) fn sole_content(p: Node, eq: Node) -> bool {
    todo!()
}
