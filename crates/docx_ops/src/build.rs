use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NewPlan builds a plan from Go values instead of JSON text: the
/// operations are Spec values (&ReplaceText{At: "0A1B2C3D", Select: "a",
/// With: "b"}), each named by its type's entry in the operation table. The
/// plan is checked and normalised exactly as a decoded one is (an empty
/// plan, an empty author, then each operation's rules), so what NewPlan
/// returns is what ParsePlan would return for the same plan written
/// out. It is how tests and tools make plans; Plan.CanonicalJSON gives the
/// text when one is needed.
///
/// A Spec type that is not in the table is a programming error and
/// panics.
pub fn new_plan(base: &SourceHash, author: &str, mode: &ChangeMode, specs: &[Box<dyn Spec>]) -> (Option<Plan>, Option<Diagnostic>) {
    todo!()
}

/// Ptr returns a pointer to v, for the optional fields of a Spec.
pub fn ptr<T: Clone + 'static>(v: &T) -> T {
    todo!()
}
