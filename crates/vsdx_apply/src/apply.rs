use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Options control a run, as xlsx apply's.
#[derive(Clone, Default)]
pub struct Options {
    pub dry_run: bool,
    pub out: String,
    pub changed_ids: bool,
    pub ids: Option<Rc<dyn ids::Source>>,
}

/// Run runs plan p (from ops.ParsePlan) against the drawing at path and
/// returns the edit result. Errors are *cli.Error with the contract's
/// codes.
pub fn run(path: &str, p: Option<&vsdx_ops::Plan>, opt: &Options) -> std::result::Result<plan::PlanResult, gostd::Error> {
    todo!()
}

/// ResultJSON writes res as the vsdx apply or create result JSON (chunk
/// CC9, contract section 4): when units is the plan's units it is
/// echoed after base, and for a create result (whose Base is empty)
/// after new_base, as pptx does; with empty units it is res.JSON().
pub fn result_json(res: &mut plan::PlanResult, units: &str, create: bool) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// inputFacts returns whether the input asks Visio to recalculate on
/// open and every integrity finding in it, opening input with the safety
/// limits.
pub(crate) fn input_facts(input: &[u8]) -> std::result::Result<(bool, Vec<vsdx_integrity::Finding>), gostd::Error> {
    todo!()
}

/// begin opens path as a plan transaction with the edit layer as its
/// workspace and the transaction id source from opt.
pub(crate) fn begin(path: &str, opt: &Options) -> std::result::Result<(Option<Rc<plan::Tx>>, Option<Rc<vsdx_edit::Workspace>>), gostd::Error> {
    todo!()
}

/// openRefusal maps a failure to open the package or its drawing.
pub(crate) fn open_refusal(err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// unwrapRun takes the op's own error back out of plan.Tx.Run's wrapping.
pub(crate) fn unwrap_run(err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// opRefusal maps op i's error: a *cli.Error is the contract error at
/// ops[i] or ops[i].<field>; an edit not-found or unreadable error is
/// not_found or unreadable_target at ops[i], as is a content types
/// stream an op must register a part in and cannot; a page with no free
/// shape ID is operation_failed at ops[i]; anything else is internal.
pub(crate) fn op_refusal(i: i64, err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// commitError maps a failure to write the sealed bytes.
pub(crate) fn commit_error(err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// opDefOf returns the op table entry of spec, by its Spec type.
pub(crate) fn op_def_of(spec: &dyn vsdx_ops::Spec) -> Option<vsdx_ops::OpDef> {
    todo!()
}

/// opAs returns the `as` alias of spec, or "" when it has none.
pub(crate) fn op_as(spec: &dyn vsdx_ops::Spec) -> String {
    todo!()
}

/// noteParts records the first op that changed each new part of pkg,
/// for invalid_output's path.
pub(crate) fn note_parts(pkg: &opc::Package, seen: &mut std::collections::BTreeMap<String, bool>, first_op: &mut std::collections::BTreeMap<String, i64>, i: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// gateFailure is the refusal of a plan whose output has a finding its
/// input lacks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct GateFailure {
    pub(crate) introduced: Vec<vsdx_integrity::Finding>,
}

impl gostd::ErrorValue for GateFailure {
    fn message(&self) -> String {
        todo!()
    }
}

gostd::sentinel! {
    /// errUnchanged stops the commit of a plan whose output is the input's
    /// bytes (netNothing).
    pub(crate) fn err_unchanged = "apply: the plan changes nothing"
}

/// netNothing ends a plan that leaves the drawing as it was: the
/// transaction is rolled back, nothing is written, and res lists no
/// change, deletion, hazard or part (ruling R2).
pub(crate) fn net_nothing(tx: &plan::Tx, res: &mut plan::PlanResult, opt: &Options) -> plan::PlanResult {
    todo!()
}

/// gateFindings returns the findings of sealed on changed parts that the
/// input lacks, scoped to the changed parts, and the findings carried
/// into copies (copies: copy to source, copyPairs), which a copy may
/// hold as often as its source held them in the input
/// (integrity.Gate).
pub(crate) fn gate_findings(input_findings: &[vsdx_integrity::Finding], sealed: &[u8], changed: &[String], copies: &std::collections::BTreeMap<vsdx_integrity::ShapeRef, vsdx_integrity::ShapeRef>) -> std::result::Result<(Vec<vsdx_integrity::Finding>, Vec<vsdx_integrity::Carried>), gostd::Error> {
    todo!()
}

/// invalidOutput is the refusal of a plan whose output has a finding its
/// input lacks: path the op that first changed the part, detail the finding.
pub(crate) fn invalid_output(introduced: &[vsdx_integrity::Finding], first_op: &std::collections::BTreeMap<String, i64>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// hazardJSON is one page hazard as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct HazardJSON {
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "detail")]
    pub detail: String,
}

/// pageForChanged is the part of a page JSON the edit result reads: its
/// objects and hazards, as raw messages so each keeps read's key order.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub(crate) struct PageForChanged {
    #[tag(json = "layers")]
    pub layers: Vec<ObjectID>,
    #[tag(json = "objects")]
    pub objects: Vec<gostd::json::RawMessage>,
    #[tag(json = "hazards")]
    pub hazards: Vec<gostd::json::RawMessage>,
    #[tag(json = "notes")]
    pub notes: Vec<gostd::json::Value>,
}

/// objectID reads the id (and parent) of one object JSON.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct ObjectID {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "parent")]
    pub parent: String,
}

/// objectProps reads the props of one object JSON.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub(crate) struct ObjectProps {
    #[tag(json = "props")]
    pub props: Vec<gostd::json::RawMessage>,
}

/// finishUnits fills res.Changed from changed, read back from sealed
/// (the package as the plan leaves it), and res.Hazards from the hazards
/// of the changed pages in input and sealed, marked new with plan.MarkNew
/// (every hazard on a shape of made, the shapes the plan created, is new)
/// and, for the copies of origins, their source named by markCopies
/// (ruling C21).
pub(crate) fn finish_units(res: &mut plan::PlanResult, input: &[u8], sealed: &[u8], units: &str, base: &str, changed: &[String], changed_ids: bool, made: &std::collections::BTreeMap<String, bool>, origins: &std::collections::BTreeMap<String, CopyOrigin>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// unreadable reports whether the changed unit a (in shape, its own
/// address for a shape) is absent from the read-back because read
/// cannot show it, not because the plan removed it: its page cannot be
/// read (unreadPages), or read left the shape (or the unit) out with a
/// note at its address (contract §10).
pub(crate) fn unreadable(a: &str, shape: &str, addr: &vsdx_vsd::Address, out: &std::collections::BTreeMap<String, Rc<PageParts>>, unread_pages: &std::collections::BTreeMap<String, bool>) -> bool {
    todo!()
}

/// unreadEntry is the changed entry of a unit the read-back cannot
/// show: its address with --changed ids, else {"id"} alone.
pub(crate) fn unread_entry(a: &str, changed_ids: bool) -> std::result::Result<gostd::json::RawMessage, gostd::Error> {
    todo!()
}

/// isNotFound reports whether err is a not_found refusal: the page the
/// read-back asked for is gone (the plan deleted it), not unreadable.
pub(crate) fn is_not_found(err: &gostd::Error) -> bool {
    todo!()
}

/// containerOf returns the page or master address holding addr.
pub(crate) fn container_of(addr: &vsdx_vsd::Address) -> String {
    todo!()
}

/// pageParts is what finishUnits reads of one page: its objects by id,
/// its props by id, and its hazards.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PageParts {
    pub(crate) objects: std::collections::BTreeMap<String, gostd::json::RawMessage>,
    /// order is the object ids in read's paint order; parent maps an
    /// object id to its group's id ("" at top level).
    pub(crate) order: Vec<String>,
    pub(crate) parent: std::collections::BTreeMap<String, String>,
    pub(crate) props: std::collections::BTreeMap<String, gostd::json::RawMessage>,
    pub(crate) hazards: Vec<plan::Hazard>,
    /// layers holds the page's layer addresses as read shows them.
    pub(crate) layers: std::collections::BTreeMap<String, bool>,
    /// noted holds each address read's notes name: an object read
    /// left out is listed there.
    pub(crate) noted: std::collections::BTreeMap<String, bool>,
}

/// readPageParts reads one page of data and returns its objects, props
/// and hazards, keeping each object's raw bytes.
pub(crate) fn read_page_parts(data: &[u8], base: &str, address: &str, units: &str) -> std::result::Result<Rc<PageParts>, gostd::Error> {
    todo!()
}

/// withDescendants returns changed with, after each changed group, every
/// descendant of it whose read form differs between in and out (a box
/// or move of a group carries its children; docs/contract.md §3, vsdx
/// groups rule), in read's paint order, each listed once.
pub(crate) fn with_descendants(changed: &[String], out: &std::collections::BTreeMap<String, Rc<PageParts>>, in_: &std::collections::BTreeMap<String, Rc<PageParts>>) -> Vec<String> {
    todo!()
}

/// descends reports whether id is a descendant of group in parent.
pub(crate) fn descends(parent: &std::collections::BTreeMap<String, String>, id: &str, group: &str) -> bool {
    todo!()
}
