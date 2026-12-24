use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// PageDeleteSpec is page.delete: delete a page: its pages.xml entry, its part, Override and relationship.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_page_delete.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct PageDeleteSpec {
    #[tag(
        json = "at",
        doc = "A page address as read shows it (page0), or $name. Its shapes, comments, data links and validation issues go with it, and so does media nothing else uses."
    )]
    pub at: String,
}

impl Runner for PageDeleteSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

impl PageDeleteSpec {
    /// DecodePlan implements cli.PlanDecoder for page.delete.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(v, path, d, &[need("at")], &mut |name, v, path, d| {
            self.decode_field(name, v, path, d);
        });
    }
}

impl Checker for PageDeleteSpec {
    /// check reports the first rule page.delete breaks: its message and its field
    /// relative to the operation, or false.
    fn check(&self) -> Option<(String, String)> {
        need_address(&self.at, "at", "a page address", &[vsdx_vsd::KIND_PAGE])
    }
}

/// pageDeleteRules are page.delete's document-independent checks, in
/// the order its check returns them. Chunk CC7.
pub(crate) static PAGE_DELETE_RULES: &[&str] = &["at must be a page address or $name"];

/// pageDeleteRefuses are page.delete's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static PAGE_DELETE_REFUSES: &[&str] = &[
    "the last foreground page",
    "a page another page uses as its background, or belongs to as a reviewer's markup",
];
