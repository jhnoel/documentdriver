use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// PageReorderSpec is page.reorder: move a page before or after another page in pages.xml order.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_page_reorder.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct PageReorderSpec {
    #[tag(
        json = "at",
        doc = "A page address as read shows it (page0), or $name."
    )]
    pub at: String,
    #[tag(
        json = "to",
        doc = "Another page address as read shows it (page1), or $name."
    )]
    pub to: String,
    #[tag(json = "position", doc = "Before or after to.", enum_ = "before,after")]
    pub position: String,
}

impl Runner for PageReorderSpec {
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

impl PageReorderSpec {
    /// DecodePlan implements cli.PlanDecoder for page.reorder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[need("at"), need("to"), need("position")],
            &mut |name, v, path, d| match name {
                "position" => {
                    cli::decode_enum(d, v, path, &["before", "after"], &mut self.position);
                }
                _ => {
                    self.decode_field(name, v, path, d);
                }
            },
        );
    }
}

impl Checker for PageReorderSpec {
    /// check reports the first rule page.reorder breaks: its message and its field
    /// relative to the operation, or false.
    fn check(&self) -> Option<(String, String)> {
        if !address_ok(&self.at, &[vsdx_vsd::KIND_PAGE]) {
            return broken("at must be a page address or $name", "at");
        }
        if !address_ok(&self.to, &[vsdx_vsd::KIND_PAGE]) {
            return broken("to must be a page address or $name", "to");
        }
        None
    }
}

/// pageReorderRules are page.reorder's document-independent checks,
/// in the order its check returns them. Chunk CC7.
pub(crate) static PAGE_REORDER_RULES: &[&str] = &[
    "at must be a page address or $name",
    "to must be a page address or $name",
];

/// pageReorderRefuses are page.reorder's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static PAGE_REORDER_REFUSES: &[&str] = &[
    "a master in at or to",
    "a place that would put a foreground page after a background page, or a background page before a foreground page",
];
