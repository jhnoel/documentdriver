use crate::*;
use ooxml_tree::Document;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Options are LaTeXToOMMLWith's settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Options {
    /// RunProperties is one w:rPr element, written with the w prefix, that
    /// every m:r of the output carries after its m:rPr; "" for none. The
    /// output root then declares xmlns:w as well as xmlns:m.
    pub run_properties: String,
}

gostd::sentinel! {
    /// errRunProperties is returned for Options.RunProperties that is not one
    /// w:rPr element with the w prefix.
    pub(crate) fn err_run_properties = "run properties must be one w:rPr element with the w prefix"
}

/// LaTeXToOMMLWith is LaTeXToOMML with options.
pub fn la_te_x_to_omml_with(latex: &str, display: bool, opt: &Options) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// withRunProperties puts rpr in every m:r of OMML this package wrote
/// (each run is "<m:r>", an optional m:rPr, then m:t; text never holds
/// "<"), and declares the w prefix on the root.
pub(crate) fn with_run_properties(omml: &str, rpr: &str) -> String {
    todo!()
}

/// RunProperties returns the run formatting an equation's runs share most:
/// the raw w:rPr (w prefix) that the most m:r elements of eq carry, the
/// first such in document order on a tie, or "" when no run has one. A
/// replacement equation's runs take it (Options.RunProperties).
pub fn run_properties(eq: ooxml_tree::Node) -> String {
    todo!()
}
