use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetList is list.set (docxdriver's set_list).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetList {
    #[tag(json = "levels", default_ = "null")]
    pub levels: Option<Vec<ListLevel>>,
    #[tag(json = "at")]
    pub at: Vec<ParagraphAddress>,
    #[tag(json = "num_id", default_ = "null")]
    pub num_id: Option<Whole>,
    #[tag(json = "format", default_ = "null", enum_ = "bullet,decimal,lowerLetter,upperLetter,lowerRoman,upperRoman", schema = "w:ST_NumberFormat")]
    pub format: Option<String>,
    #[tag(json = "level", default_ = "0")]
    pub level: Whole,
    #[tag(json = "start", default_ = "null")]
    pub start: Option<Whole>,
    #[tag(json = "remove", default_ = "false")]
    pub remove: bool,
}

impl Spec for SetList {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opListSet is list.set's entry in the operation table.
// PORT: the Go variable opListSet (run_list_set.go:27); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_list_set() -> OpDef {
    todo!()
}

impl SetList {
    /// Run sets the list membership of paragraphs of the main document
    /// (lists.rs set_list): into an existing list instance (num_id, at a
    /// level it defines), into a new definition (format or levels), or out of
    /// any list (remove: w:numId 0, which ends inherited membership too).
    /// Definitions are only appended, never changed: a start, or a tracked
    /// change joining an instance nothing refers to yet, gets a clone of the
    /// instance (with a w:startOverride for a start), so rejecting takes back
    /// only what the change added. Each paragraph's change is a tracked
    /// paragraph property change; direct mode accepts it.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// membership replaces only the list membership in w:pPr ppr: w:ilvl and
/// w:numId (no w:ilvl when the paragraph leaves its list); its other
/// properties stay.
pub(crate) fn membership(h: &ooxml_edit::Handle, ppr: impl Into<Option<Node>>, num_id: &str, level: Whole, remove: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// setVal gives element e's child w:local the w:val value.
pub(crate) fn set_val(h: &ooxml_edit::Handle, e: impl Into<Option<Node>>, local: &str, value: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Env {
    /// numberingTree is the numbering part, added empty when there is none; a
    /// part that cannot be read is the op's unreadable target (W10).
    pub(crate) fn numbering_tree(&self) -> std::result::Result<(String, Rc<ooxml_edit::Handle>, Node), gostd::Error> {
        todo!()
    }

    /// listInstance returns the w:numId the paragraphs join, writing what it
    /// needs into the numbering part.
    pub(crate) fn list_instance(&self, o: &SetList, x: &docx_model::XML, main_part: &str, numbering: &str, h: &ooxml_edit::Handle, root: impl Into<Option<Node>>) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

impl SetList {
    /// newLevels are the levels of a new definition (lists.rs): levels as
    /// given, or nine of format (decimal by default) labelled "•" or "%N.",
    /// the selected level starting at start.
    pub(crate) fn new_levels(&self) -> Vec<docx_build::ListLevel> {
        todo!()
    }
}
