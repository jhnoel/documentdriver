use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Hazard is a place where the document, after a plan, contradicts
/// itself, as the format's read model reports it. Kinds are the format's
/// (pptx: stale-connector, dangling-glue, group-frame, inset-overflow). New is set when
/// the output has an occurrence of the fault that the input did not have
/// (MarkNew).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct Hazard {
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "detail")]
    pub detail: String,
    #[tag(json = "new")]
    pub new: bool,
}

/// MarkNew returns after with New set on each hazard the input did not
/// have (ruling C21): one on a unit the plan created (its output address
/// is in created: made fresh or as a copy), whatever the input held at
/// that address, since a created unit can take the address of one the
/// plan deleted; otherwise one whose kind and id are not in before. It
/// never fixes a hazard; it only says which ones the plan introduced.
pub fn mark_new(before: &[Hazard], after: &[Hazard], created: &std::collections::BTreeMap<String, bool>) -> Vec<Hazard> {
    todo!()
}

/// Result is the engine side of a plan's edit result: what every format
/// returns. A format adds its own leading fields (pptx: the slide and the
/// units) through JSON's head.
///
/// (Go: `Result`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanResult {
    /// Base is the hash of the input document ("sha256:<hex>"); NewBase
    /// the hash of the file written ("" on a dry run). The format's CLI
    /// fills them in; "" leaves the key out.
    pub base: String,
    pub new_base: String,
    pub dry_run: bool,
    /// Saved is the file written ("" for a dry run).
    pub saved: String,
    /// Aliases maps each alias (without $) to the id it names.
    pub aliases: std::collections::BTreeMap<String, String>,
    /// Changed holds the new and changed units, each as the format's JSON
    /// view shows it. Deleted lists removed units' input ids.
    pub changed: Vec<gostd::json::RawMessage>,
    pub deleted: Vec<String>,
    pub hazards: Vec<Hazard>,
    /// Parts lists the package parts the plan changed.
    pub parts: Vec<String>,
}

/// NewResult returns an empty result: every list empty, not nil, so that
/// the JSON shows [] and {}.
pub fn new_result() -> PlanResult {
    todo!()
}

/// Field is one leading key of a result's JSON.
#[derive(Clone)]
pub struct Field {
    pub key: String,
    pub value: Rc<dyn std::any::Any>,
}

impl PlanResult {
    /// JSON writes the result with one key per line, head first, and each
    /// changed unit and hazard on its own line.
    pub fn json(&self, head: &[Field]) -> std::result::Result<Vec<u8>, gostd::Error> {
        todo!()
    }
}
