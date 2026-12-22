use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Status is a coverage status. Read statuses say what the views show of
/// a path, write statuses what plans can do to it; an item has one of
/// each, and its overall status is the strongest (Overall).
pub type Status = String;

/// projected in the JSON and SVG views
pub const READ_MODELLED: &str = "read-modelled";

/// settable through a plan
pub const WRITE_CODEC: &str = "write-codec";

/// settable, and written back as shown it is a no-op
pub const ROUND_TRIP_LAW: &str = "round-trip-law";

/// shown as raw XML, or carried untouched by the codec that rewrites its element
pub const PRESERVED_RAW: &str = "preserved-raw";

/// the read model records an omission
pub const OMITTED_WITH_REASON: &str = "omitted-with-reason";

/// excluded by the design
pub const NON_GOAL: &str = "non-goal";

/// none of the above: the gap list
pub const UNKNOWN: &str = "unknown";

/// Dim is the dimension a claim speaks for.
pub type Dim = String;

/// Dimensions.
pub const READ: &str = "read";

pub const WRITE: &str = "write";

/// Claim declares what one reader or codec honours: the paths (patterns,
/// below) and, for an enumerated attribute, the values. Every claim except
/// non-goals is checked against behaviour by this package's tests: a read
/// claim by changing the path in a probe deck and comparing the views, a
/// write claim by a plan that sets it, a carry claim by a plan that
/// rewrites the element around it.
///
/// Patterns are universe paths with "*" for any run of characters within
/// one step, "**" for any number of whole steps (zero included) and
/// "{a,b}" for alternatives. Within a dimension the first matching claim
/// decides.
#[derive(Clone, Default)]
pub struct Claim {
    pub by: String,
    pub dim: Dim,
    pub status: Status,
    pub paths: Vec<String>,
    /// Except are patterns the claim does not cover although Paths match.
    pub except: Vec<String>,
    /// Values, for an enumerated attribute, lists the values the claim
    /// covers; nil covers every value.
    pub values: Vec<String>,
    /// Facet names a per-value capability instead of a status: Has says
    /// which values have it, and the claim does not set the paths' status.
    /// Has reads the code's own table, so the facet follows the code.
    pub facet: String,
    pub has: Option<Rc<dyn Fn(&str) -> bool>>,
    pub note: String,
    pub(crate) once: Cell<()>,
    pub(crate) res: RefCell<Vec<Rc<()>>>,
    pub(crate) exc: RefCell<Vec<Rc<()>>>,
}

impl Claim {
    /// Matches reports whether path matches one of the claim's patterns.
    pub fn matches(&self, path: &str) -> bool {
        todo!()
    }

    /// Covers reports whether the claim covers value v (all values when it
    /// lists none).
    pub fn covers(&self, v: &str) -> bool {
        todo!()
    }
}

/// compilePattern compiles a coverage path pattern into a regular expression.
pub(crate) fn compile_pattern(p: &str) -> Rc<()> {
    todo!()
}

/// splitSteps splits a pattern at the slashes outside braces.
pub(crate) fn split_steps(p: &str) -> Vec<String> {
    todo!()
}

/// stepRegexp converts one pattern step into a regular expression.
pub(crate) fn step_regexp(s: &str) -> String {
    todo!()
}

/// Decide returns the first claim of dimension d (status claims, not
/// facets) matching path, or nil.
pub fn decide(d: &str, path: &str) -> Option<Rc<Claim>> {
    todo!()
}

/// Facets returns the facet claims matching path.
pub fn facets(path: &str) -> Vec<Rc<Claim>> {
    todo!()
}
