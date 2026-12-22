use crate::*;
use ooxml_tree::Document;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// OMMLToLaTeX writes an m:oMath or m:oMathPara element in the grammar's
/// canonical LaTeX (without $ delimiters). display is true for an
/// m:oMathPara, whose m:oMath elements are the lines, separated by \\.
/// losses lists what the element holds that the grammar cannot carry; it
/// is empty when the conversion is lossless.
pub fn omml_to_la_te_x(n: impl Into<Option<ooxml_tree::Node>>) -> (String, bool, Vec<Loss>) {
    todo!()
}

/// LaTeXToOMML compiles LaTeX in the grammar (without $ delimiters) to
/// Office Math: an m:oMathPara with one m:oMath per line when display is
/// set, otherwise an m:oMath, declaring xmlns:m. Malformed LaTeX and
/// unknown commands are errors wrapping ErrInvalidLaTeX.
pub fn la_te_x_to_omml(latex: &str, display: bool) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// CanonicalLaTeX parses LaTeX in the grammar and writes it back in the
/// canonical form OMMLToLaTeX writes.
pub fn canonical_la_te_x(latex: &str, display: bool) -> std::result::Result<String, gostd::Error> {
    todo!()
}

gostd::sentinel! {
    /// errDelimiters is returned for text that is not one delimited equation.
    pub(crate) fn err_delimiters = "an equation is $...$ or \\(...\\) inline, or $$...$$ or \\[...\\] display"
}

/// SplitDelimiters removes the math delimiters around an equation:
/// $...$ and \(...\) are inline, $$...$$ and \[...\] display.
pub fn split_delimiters(s: &str) -> std::result::Result<(String, bool), gostd::Error> {
    todo!()
}

/// Delimit wraps LaTeX in $...$ (inline) or $$...$$ (display).
pub fn delimit(latex: &str, display: bool) -> String {
    todo!()
}
