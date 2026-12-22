use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Files under eval/coverage.
pub const UNIVERSE_FILE: &str = "universe.json";

pub const COUNTS_FILE: &str = "corpus.json";

pub const REPORT_FILE: &str = "coverage.json";

pub const MARKDOWN_FILE: &str = "coverage.md";

/// statusOrder ranks overall statuses, strongest first.
pub(crate) static STATUS_ORDER: &'static [&'static str] = &[
    "round-trip-law",
    "write-codec",
    "read-modelled",
    "preserved-raw",
    "omitted-with-reason",
    "non-goal",
    "unknown",
];

/// readOrder and writeOrder list each dimension's statuses, strongest
/// first.
pub(crate) static READ_ORDER: &'static [&'static str] = &["read-modelled", "preserved-raw", "omitted-with-reason", "non-goal", "unknown"];

pub(crate) static WRITE_ORDER: &'static [&'static str] = &["round-trip-law", "write-codec", "preserved-raw", "non-goal", "unknown"];

/// rankIn returns the rank of s in order, or len(order) when absent.
pub(crate) fn rank_in(order: &[Status], s: &str) -> i64 {
    todo!()
}

/// ReportItem is one universe item with its statuses and corpus weight.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct ReportItem {
    #[tag(json = "path")]
    pub path: String,
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "read")]
    pub read: Status,
    #[tag(json = "write")]
    pub write: Status,
    #[tag(json = "status")]
    pub status: Status,
    #[tag(json = "read_by,omitempty")]
    pub read_by: String,
    #[tag(json = "write_by,omitempty")]
    pub write_by: String,
    /// Derived says the statuses were raised from the item's content (a
    /// root or object reference, not probed itself).
    #[tag(json = "derived,omitempty")]
    pub derived: bool,
    #[tag(json = "count")]
    pub count: i64,
    #[tag(json = "object_count")]
    pub in_obj: i64,
    /// Facets are path-level capabilities (a facet claim without a
    /// per-value Has), such as "validated".
    #[tag(json = "facets,omitempty")]
    pub facets: Vec<String>,
    #[tag(json = "values,omitempty")]
    pub values: Vec<ReportValue>,
}

/// ReportValue is one value of an enumerated attribute.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct ReportValue {
    #[tag(json = "value")]
    pub value: String,
    #[tag(json = "read")]
    pub read: Status,
    #[tag(json = "write")]
    pub write: Status,
    #[tag(json = "facets,omitempty")]
    pub facets: Vec<String>,
    #[tag(json = "count")]
    pub count: i64,
}

/// Tally counts items and their corpus weight.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct Tally {
    #[tag(json = "items")]
    pub items: i64,
    #[tag(json = "weight")]
    pub weight: i64,
    /// ObjWeight is the weight found in objects only.
    #[tag(json = "object_weight")]
    pub obj_weight: i64,
}

/// Summary tallies one dimension by status.
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub struct Summary(pub std::collections::BTreeMap<Status, Tally>);

impl Summary {
    /// add tallies one report item into the summary.
    pub(crate) fn add(&mut self, st: &str, it: &ReportItem) {
        todo!()
    }
}

/// ReportOp is one cell of the operation matrix.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct ReportOp {
    #[tag(json = "op")]
    pub op: String,
    #[tag(json = "field,omitempty")]
    pub field: String,
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "status")]
    pub status: OpStatus,
    #[tag(json = "note,omitempty")]
    pub note: String,
}

/// Report is the joined coverage report written to coverage.json.
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub struct Report {
    #[tag(json = "universe")]
    pub universe: gostd::json::Value,
    #[tag(json = "corpus")]
    pub corpus: gostd::json::Value,
    #[tag(json = "read")]
    pub read: Summary,
    #[tag(json = "write")]
    pub write: Summary,
    #[tag(json = "overall")]
    pub overall: Summary,
    #[tag(json = "kinds")]
    pub kinds: std::collections::BTreeMap<String, Summary>,
    #[tag(json = "values")]
    pub values: std::collections::BTreeMap<String, Summary>,
    #[tag(json = "operations")]
    pub operations: Vec<ReportOp>,
    #[tag(json = "claims")]
    pub claims: Vec<ReportClaim>,
    #[tag(json = "items")]
    pub items: Vec<ReportItem>,
}

/// ReportClaim lists a registry claim and how many items it decides.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct ReportClaim {
    #[tag(json = "by")]
    pub by: String,
    #[tag(json = "dim,omitempty")]
    pub dim: Dim,
    #[tag(json = "status,omitempty")]
    pub status: Status,
    #[tag(json = "facet,omitempty")]
    pub facet: String,
    #[tag(json = "items")]
    pub items: i64,
    #[tag(json = "note,omitempty")]
    pub note: String,
}

/// kindOf names the table an item is reported under.
pub(crate) fn kind_of(it: &Item, u: &Universe) -> String {
    todo!()
}

/// Build joins the universe, the registry, the operation matrix and the
/// corpus counts.
pub fn build(u: &Universe, c: &Counts) -> std::result::Result<Report, gostd::Error> {
    todo!()
}

/// Probed reports whether the tests probe an item, so that its statuses
/// come from the registry: every element and attribute below a root,
/// except xsd:any and object elements below a group or shape tree, plus
/// the roots that sit below their part's document element outside the
/// slide (layout and master colour maps, text styles, the slide size, the
/// default text style, the theme's schemes), probed by removing them.
/// Other roots, object references and xsd:any items are not probed: a
/// root or object reference takes the strongest status of its content,
/// and xsd:any only a non-goal.
pub fn probed(it: &Item, u: &Universe) -> bool {
    todo!()
}

/// parentOf returns the path above p, or empty for a root.
pub(crate) fn parent_of(p: &str) -> String {
    todo!()
}

/// lastStepOf returns the final slash-separated step of p.
pub(crate) fn last_step_of(p: &str) -> String {
    todo!()
}

/// overall is the strongest of an item's read and write statuses.
pub(crate) fn overall(read: &str, write: &str) -> Status {
    todo!()
}

/// values gives each value of an enumerated item its own statuses: a
/// claim with Values covers only those, and facets list the values that
/// have them.
pub(crate) fn values(u: &Universe, it: &Item, ri: &ReportItem, c: &Counts) -> Vec<ReportValue> {
    todo!()
}

impl Report {
    /// Markdown renders the report's summary tables.
    pub fn markdown(&self) -> Vec<u8> {
        todo!()
    }

    /// valueDetail lists the enumerated attributes a reader or codec covers
    /// only in part, and the facets.
    pub(crate) fn value_detail(&self, b: Option<&Vec<u8>>) {
        todo!()
    }
}

/// contains reports whether s holds v.
pub(crate) fn contains(s: &[String], v: &str) -> bool {
    todo!()
}

impl Report {
    /// totalWeight sums overall weight and object weight.
    pub(crate) fn total_weight(&self) -> (i64, i64) {
        todo!()
    }
}

/// pct returns n as a percentage of d, or 0 when d is 0.
pub(crate) fn pct(n: i64, d: i64) -> f64 {
    todo!()
}

/// shortCommit returns the 8-character commit from a POI URL, else the URL.
pub(crate) fn short_commit(url: &str) -> String {
    todo!()
}
