use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetPageMargins is section.set_margins (docxdriver's set_page_margins).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetPageMargins {
    #[tag(json = "at", doc = "The section: section:<paraId> as read shows it, section:final, section:N (positional) or section:$name; section 1 when omitted.", default_ = "null")]
    pub at: Option<SectionAddress>,
    #[tag(json = "top", default_ = "null")]
    pub top: Option<Points>,
    #[tag(json = "right", default_ = "null")]
    pub right: Option<Points>,
    #[tag(json = "bottom", default_ = "null")]
    pub bottom: Option<Points>,
    #[tag(json = "left", default_ = "null")]
    pub left: Option<Points>,
    #[tag(json = "header", default_ = "null")]
    pub header: Option<Points>,
    #[tag(json = "footer", default_ = "null")]
    pub footer: Option<Points>,
    #[tag(json = "gutter", default_ = "null")]
    pub gutter: Option<Points>,
}

impl Spec for SetPageMargins {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSectionSetMargins is section.set_margins's entry in the operation table.
// PORT: the Go variable opSectionSetMargins (run_section_set_margins.go:25); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_section_set_margins() -> OpDef {
    todo!()
}

/// pageMarginDefaults are the margins a new w:pgMar starts from: CT_PageMar
/// requires all seven attributes, and these are Word's (layout.rs
/// ensure_pg_mar).
pub(crate) static PAGE_MARGIN_DEFAULTS: [(&'static str, i64,); 7] = [
    ("top", 1440,),
    ("right", 1440,),
    ("bottom", 1440,),
    ("left", 1440,),
    ("header", 720,),
    ("footer", 720,),
    ("gutter", 0,),
];

impl SetPageMargins {
    /// Run sets the section's page margins (layout.rs set_page_margins_typed):
    /// the given attributes of its w:pgMar, created with Word's defaults when
    /// the section has none. Track mode records the properties before the
    /// change in a w:sectPrChange (its author's own pending one keeps its
    /// snapshot; another author's is refused); direct mode accepts it.
    /// Margins already as given write nothing.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// textArea refuses margins that leave the page no text area: left and
    /// right together as wide as the page or wider, or top and bottom (each
    /// by its size: a negative one keeps the text clear of the header or
    /// footer at that distance) as tall or taller. Margins the op leaves out
    /// are the section's (Word's defaults when it has none), and so is the
    /// page (Word's default letter page when it has no w:pgSz). The fault is
    /// at the first of the pair the op sets.
    pub(crate) fn text_area(&self, sect: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// formatPoints writes a length in twips as points for a message.
pub(crate) fn format_points(twips: i64) -> String {
    todo!()
}
