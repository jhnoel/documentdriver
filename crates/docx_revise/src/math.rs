use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// mathControl returns the Office Math structure (m:f, m:sSup, m:m, ...)
/// whose own revision mark w is: a w:ins or w:del in the m:ctrlPr of the
/// structure's properties (CT_MathCtrlIns, CT_MathCtrlDel), which records
/// the structure itself as inserted or deleted. It returns nil for any
/// other wrapper, and for a mark in an argument's own m:ctrlPr.
pub(crate) fn math_control(w: Node) -> Option<Node> {
    todo!()
}

impl Settler {
    /// noteMath records the equation (m:oMath) that holds n, so that
    /// emptiedMath can remove it if settling leaves it without content.
    pub(crate) fn note_math(&mut self, n: Node) {
        todo!()
    }

    /// removeControl removes Office Math structure st, whose revision goes
    /// (an accepted deletion or a rejected insertion of the structure): the
    /// content of its arguments, a matrix's through its rows, stays in the
    /// structure's place in order, and the revisions that content carries
    /// are settled in their turn; the structure, its properties and its
    /// arguments' own properties go.
    pub(crate) fn remove_control(&self, st: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// emptiedMath removes each equation that held a settled revision whose
    /// content went and is left with no element: an equation deleted whole
    /// (every run and structure of it under the author's w:del) leaves no
    /// empty m:oMath, which Word shows as an empty equation box. An
    /// m:oMathPara left without an equation goes with its last one. An empty
    /// equation the input had held no such revision and stays.
    pub(crate) fn emptied_math(&self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
