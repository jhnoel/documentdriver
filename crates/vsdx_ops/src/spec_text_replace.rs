use crate::*;
use cli::PlanStruct;
use std::rc::Rc;

/// TextReplaceSpec is text.replace: replace exact text in a shape's text (at a shape) or in every shape of a page (at a page) or of the drawing (at "document"): select, with, and occurrence or all, as pptx's text.replace.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_text_replace.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextReplaceSpec {
    #[tag(
        json = "at",
        doc = "A shape or page address as read shows it (page0/s1 or page0), $name, or \"document\": every page, in the order read lists them."
    )]
    pub at: String,
    #[tag(json = "select", doc = "Exact text to find, as read shows text.")]
    pub select: String,
    #[tag(json = "with", doc = "The replacement text.")]
    pub with: String,
    #[tag(
        json = "occurrence",
        plan = "optional",
        doc = "Which match, from 1, in paint order (over a document, page after page); not with all. With neither, several matches are refused as ambiguous."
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
        if self.at != plan::DOCUMENT
            && !address_ok(&self.at, &[vsdx_vsd::KIND_SHAPE, vsdx_vsd::KIND_PAGE])
        {
            return broken(
                "at must be a shape or page address, $name or \"document\"",
                "at",
            );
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
    "at must be a shape or page address, $name or \"document\"",
    "select must not be empty",
    "occurrence is 1 or more",
    "occurrence and all exclude each other",
];

/// textReplaceRefuses are text.replace's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static TEXT_REPLACE_REFUSES: &[&str] = &[
    "a master shape, or a shape in a stencil: both are read only",
    "a container, list or callout named by at; on a page or in the document they are skipped, and when only they have a match it is not_found (select)",
    "an object of kind picture or other",
    "a match that crosses a paragraph or line break, or touches a field",
    "a page that cannot be read, with at \"document\": unreadable_target",
    "several matches with neither occurrence nor all: ambiguous (select)",
];
