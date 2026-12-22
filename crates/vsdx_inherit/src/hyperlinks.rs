use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Hyperlink is one effective Hyperlink row of a shape in read's form
/// (docs/contract.md §8): the row name, the six text cells as stored
/// ("" when no sheet on the chain stores the cell), the three boolean
/// cells (false when absent), where the row is stored, and the cells
/// whose stored value is not a boolean (Bad), which read leaves out
/// and names in omitted. Read shows it and object.set compares a plan's
/// hyperlinks with it, so both use this one decoding.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hyperlink {
    pub name: String,
    pub description: String,
    pub address: String,
    pub sub_address: String,
    pub extra_info: String,
    pub frame: String,
    pub sort_key: String,
    pub new_window: bool,
    pub default: bool,
    pub invisible: bool,
    pub origin: Origin,
    pub bad: Vec<String>,
}

impl Resolver {
    /// Hyperlinks returns the effective Hyperlink rows of s in Rows order
    /// (the master's rows, then the shape's own), each cell resolved
    /// through Cell (the shape's own, else its master's).
    pub fn hyperlinks(&self, s: Option<&Shape>) -> Vec<Hyperlink> {
        todo!()
    }
}
