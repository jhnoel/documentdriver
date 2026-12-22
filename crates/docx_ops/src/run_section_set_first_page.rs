use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetFirstPageMode is section.set_first_page (docxdriver's set_first_page_mode).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetFirstPageMode {
    #[tag(json = "at", doc = "The section: section:<paraId> as read shows it, section:final, section:N (positional) or section:$name; section 1 when omitted.", default_ = "null")]
    pub at: Option<SectionAddress>,
    #[tag(json = "enabled", doc = "Whether the section's first page has its own header and footer (w:titlePg).")]
    pub enabled: bool,
}

impl Spec for SetFirstPageMode {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSectionSetFirstPage is section.set_first_page's entry in the operation table.
// PORT: the Go variable opSectionSetFirstPage (run_section_set_first_page.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_section_set_first_page() -> OpDef {
    todo!()
}

impl SetFirstPageMode {
    /// Run turns the section's distinct first page (w:titlePg) on or off
    /// (layout.rs set_first_page_mode): w:val 1 or 0 on its w:titlePg (a
    /// w:titlePg this plan made is removed instead of turned off),
    /// recorded in a w:sectPrChange in track mode. A section already so
    /// writes nothing; one with a pending property change is refused as
    /// section.set_layout refuses it.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
