use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// TextReplaceSpec is text.replace: replace exact text in a shape's text (at a shape) or in every shape of a page (at a page): select, with, and occurrence or all, as pptx's text.replace.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_text_replace.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextReplaceSpec {
    #[tag(
        json = "at",
        doc = "A shape or page address as read shows it (page0/s1 or page0), or $name."
    )]
    pub at: String,
    #[tag(json = "select", doc = "Exact text to find, as read shows text.")]
    pub select: String,
    #[tag(json = "with", doc = "The replacement text.")]
    pub with: String,
    #[tag(
        json = "occurrence",
        plan = "optional",
        doc = "1-based: which match, counting in paint order; not with all."
    )]
    pub occurrence: i64,
    #[tag(
        json = "all",
        plan = "optional",
        doc = "Replace every match; not with occurrence."
    )]
    pub all: bool,
}

impl Runner for TextReplaceSpec {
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

impl TextReplaceSpec {
    /// DecodePlan implements cli.PlanDecoder for text.replace.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[
                need("at"),
                need("select"),
                need("with").xml(),
                may("occurrence"),
                may("all"),
            ],
            &mut |name, v, path, d| {
                self.decode_field(name, v, path, d);
            },
        );
    }
}

impl Checker for TextReplaceSpec {
    /// check reports the first rule text.replace breaks: its message and its field
    /// relative to the operation, or false.
    fn check(&self) -> Option<(String, String)> {
        if !address_ok(&self.at, &[vsdx_vsd::KIND_SHAPE, vsdx_vsd::KIND_PAGE]) {
            return broken("at must be a shape or page address or $name", "at");
        }
        if self.select.is_empty() {
            return broken("select must not be empty", "select");
        }
        if self.occurrence < 0 {
            return broken("occurrence is 1 or more", "occurrence");
        }
        if self.occurrence > 0 && self.all {
            return broken("occurrence and all exclude each other", "all");
        }
        None
    }
}

/// textReplaceRules are text.replace's document-independent checks,
/// in the order its check returns them. Chunk CC7.
pub(crate) static TEXT_REPLACE_RULES: &[&str] = &[
    "at must be a shape or page address or $name",
    "select must not be empty",
    "occurrence is 1 or more",
    "occurrence and all exclude each other",
];

/// textReplaceRefuses are text.replace's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static TEXT_REPLACE_REFUSES: &[&str] = &[
    "containers, lists and callouts are skipped by a page-wide replace",
    "containers/lists/callouts: a container, list or callout named directly at at (User.msvStructureType) is not edited in v1",
    "masters and stencils: a master shape (masters cannot be edited) or a shape in a stencil (stencils cannot be edited)",
    "text on a picture or other read-only kind (Foreign or guide shape)",
    "a match crossing a paragraph or line break or touching a field",
];
