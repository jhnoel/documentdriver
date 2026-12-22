use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CurrentEquations returns the paragraph's current equations in document
/// order: every m:oMath and m:oMathPara (by local name) inside it that is
/// not inside a deletion, another m:oMathPara or a nested paragraph.
pub fn current_equations(p: Node) -> Vec<Node> {
    todo!()
}
