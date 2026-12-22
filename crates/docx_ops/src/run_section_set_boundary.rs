use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetSectionBoundary is section.set_boundary (docxdriver's set_section_boundary).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetSectionBoundary {
    #[tag(json = "at")]
    pub at: ParagraphAddress,
    #[tag(json = "remove", default_ = "false")]
    pub remove: bool,
    #[tag(json = "break_type", default_ = "null", enum_ = "nextPage,continuous,oddPage,evenPage,nextColumn", schema = "w:ST_SectionMark")]
    pub break_type: Option<String>,
}

impl Spec for SetSectionBoundary {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSectionSetBoundary is section.set_boundary's entry in the operation table.
// PORT: the Go variable opSectionSetBoundary (run_section_set_boundary.go:21); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_section_set_boundary() -> OpDef {
    todo!()
}

impl SetSectionBoundary {
    /// Run makes a body paragraph end a section, or stops it ending one
    /// (sections.rs boundary). Word records no revision for a section break,
    /// so track mode refuses. Adding a boundary at paragraph X splits the
    /// section holding X: the new section, section:X, ends at X and starts as
    /// a copy of the properties of the section it was split from (its
    /// headers and footers included), with break_type as its w:type. Removing
    /// X's boundary merges its section into the one after it, which keeps
    /// its own properties and takes the removed section's header and footer
    /// references of the kinds it has none of, so its stories do not change;
    /// section:X then names nothing (not_found for later operations).
    /// Paragraphs with a pending property change, and sections with one, are
    /// refused: settle them first.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// carryStories gives section properties next a copy of each header and
/// footer reference of old whose kind next has none of, after next's own
/// references (sections.rs: the merged section keeps the stories it
/// showed).
pub(crate) fn carry_stories(h: &ooxml_edit::Handle, old: Node, next: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// refKind is a story reference's w:type, default when absent.
pub(crate) fn ref_kind(ref_: impl Into<Option<Node>>) -> String {
    todo!()
}
