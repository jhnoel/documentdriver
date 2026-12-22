use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// OMMLNamespace is the Office Math namespace.
pub const OMML_NAMESPACE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// mergeBlockEquations joins each run of block equations in a paragraph
/// that are separated only by whitespace into one equation: one
/// m:oMathPara holding every m:oMath of the run, in order, rather than one
/// oMathPara per equation with whitespace runs between them. The merged
/// LaTeX is the parts joined by \\, the form a single display equation of
/// several lines takes in LaTeX (which the converter compiles to one
/// m:oMathPara of several m:oMath), so the merged LaTeX and OMML agree. Equations merge only when they carry the same revision wrapping;
/// the whitespace between them is dropped.
pub(crate) fn merge_block_equations(items: &[Item]) -> std::result::Result<Vec<Item>, gostd::Error> {
    todo!()
}

/// isBlockEquation reports whether it is a displayed equation atom.
pub(crate) fn is_block_equation(it: &Item) -> bool {
    todo!()
}

/// isWhitespaceChar reports whether it is a whitespace character atom.
pub(crate) fn is_whitespace_char(it: &Item) -> bool {
    todo!()
}

gostd::sentinel! {
    pub(crate) fn err_block_omml = "equation converter returned a block equation that is not one m:oMathPara of m:oMath elements"
}

/// mergeOMathParas concatenates the m:oMath children of each block
/// equation's m:oMathPara under one new m:oMathPara.
pub(crate) fn merge_o_math_paras(run: &[Atom]) -> std::result::Result<Atom, gostd::Error> {
    todo!()
}
