use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// TextReplaceSpec is text.replace: replace exact text in a shape's text (at a shape) or in every shape of a page (at a page): select, with, and occurrence or all, as pptx's text.replace.
/// Designer-owned (the spec, its decoding and its rules); the op's chunk
/// adds Run in run_text_replace.go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct TextReplaceSpec {
    #[tag(json = "at", doc = "A shape or page address as read shows it (page0/s1 or page0), or $name.")]
    pub at: String,
    #[tag(json = "select", doc = "Exact text to find, as read shows text.")]
    pub select: String,
    #[tag(json = "with", doc = "The replacement text.")]
    pub with: String,
    #[tag(json = "occurrence", plan = "optional", doc = "1-based: which match, counting in paint order; not with all.")]
    pub occurrence: i64,
    #[tag(json = "all", plan = "optional", doc = "Replace every match; not with occurrence.")]
    pub all: bool,
}

impl Checker for TextReplaceSpec {
    fn check(&self) -> (String, String, bool) {
        todo!() // PORT: call the method of the same name
    }
}

impl Runner for TextReplaceSpec {
    fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, ids: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl TextReplaceSpec {
    /// DecodePlan implements cli.PlanDecoder for text.replace.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// check reports the first rule text.replace breaks: its message and its field
    /// relative to the operation, or false.
    pub(crate) fn check(&self) -> Option<(String, String)> {
        todo!()
    }
}

/// textReplaceRules are text.replace's document-independent checks,
/// in the order its check returns them. Chunk CC7.
pub(crate) static TEXT_REPLACE_RULES: &'static [&'static str] = &[
    "at must be a shape or page address or $name",
    "select must not be empty",
    "occurrence is 1 or more",
    "occurrence and all exclude each other",
];

/// textReplaceRefuses are text.replace's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static TEXT_REPLACE_REFUSES: &'static [&'static str] = &[
    "containers, lists and callouts are skipped by a page-wide replace",
    "containers/lists/callouts: a container, list or callout named directly at at (User.msvStructureType) is not edited in v1",
    "masters and stencils: a master shape (masters cannot be edited) or a shape in a stencil (stencils cannot be edited)",
    "text on a picture or other read-only kind (Foreign or guide shape)",
    "a match crossing a paragraph or line break or touching a field",
];

// PORT: Go func init here.
