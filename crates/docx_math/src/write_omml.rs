use crate::*;
use ooxml_tree::Document;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// writeOMML writes the model as an m:oMath (inline) or m:oMathPara
/// (display) fragment declaring xmlns:m.
pub(crate) fn write_omml(eq: &Equation) -> String {
    todo!()
}

/// runProps are what an m:rPr says besides the style.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RunProps {
    pub(crate) brk: bool,
    pub(crate) aln_at: i64,
    pub(crate) aln: bool,
}

/// writeOMMLList writes list l as OMML to b, carrying line-break and alignment marks on runs.
pub(crate) fn write_omml_list(b: &mut String, l: &List) {
    todo!()
}

/// allDefault reports whether every character of a math run has its
/// default style, so the run needs no m:sty.
pub(crate) fn all_default(r: &Run) -> bool {
    todo!()
}

/// writeOMMLRun writes an m:r; r.sty "" writes no m:sty.
pub(crate) fn write_omml_run(b: &mut String, r: &Run, pr: RunProps) {
    todo!()
}

/// needsPreserve reports whether text t needs xml:space preserve for its whitespace.
pub(crate) fn needs_preserve(t: &str) -> bool {
    todo!()
}

/// escapeMT escapes m:t text; a carriage return becomes a reference, as an
/// XML parser would turn a literal one into a line feed.
pub(crate) fn escape_mt(t: &str) -> String {
    todo!()
}

/// writeOMMLArg writes list l as an m:name argument element to b.
pub(crate) fn write_omml_arg(b: &mut String, name: &str, l: &List) {
    todo!()
}

/// val returns the m:name property element with value v, attribute-escaped.
pub(crate) fn val(name: &str, v: &str) -> String {
    todo!()
}

/// onIf returns an m:name element when on is true, otherwise the empty string.
pub(crate) fn on_if(name: &str, on: bool) -> String {
    todo!()
}

/// writeOMMLNode writes node n as its OMML element to b.
pub(crate) fn write_omml_node(b: &mut String, n: &dyn Node) {
    todo!()
}
