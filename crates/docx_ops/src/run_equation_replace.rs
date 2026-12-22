use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ReplaceEquation is equation.replace (docxdriver's replace_equation).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ReplaceEquation {
    #[tag(json = "at")]
    pub at: EquationAddress,
    #[tag(json = "latex", doc = "The new equation, in LaTeX.")]
    pub la_te_x: String,
    #[tag(json = "display", default_ = "null")]
    pub display: Option<bool>,
}

impl Spec for ReplaceEquation {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opEquationReplace is equation.replace's entry in the operation table.
// PORT: the Go variable opEquationReplace (run_equation_replace.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_equation_replace() -> OpDef {
    todo!()
}

impl ReplaceEquation {
    /// Run replaces an equation that stands directly in its paragraph
    /// (equations.rs replace) with the LaTeX converted to Office Math, its
    /// runs carrying the replaced equation's most common run properties
    /// (math.RunProperties), so the replacement keeps its font, size and
    /// colour. display unset keeps the target's form (a display target is
    /// m:oMathPara); LaTeX with display lines is refused on an inline one.
    /// Track mode deletes the old equation and inserts the new one after it;
    /// direct mode accepts both.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
