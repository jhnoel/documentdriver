use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DeleteParagraphs is paragraph.delete (docxdriver's delete_paragraphs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct DeleteParagraphs {
    #[tag(json = "at")]
    pub at: Vec<ParagraphAddress>,
}

impl Spec for DeleteParagraphs {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opParagraphDelete is paragraph.delete's entry in the operation table.
// PORT: the Go variable opParagraphDelete (run_paragraph_delete.go:23); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_paragraph_delete() -> OpDef {
    todo!()
}

/// topLevel reports whether p is a paragraph of the body story itself
/// (is_top_level_body_paragraph): not inside a table, a text box, a
/// content control or an embedded object.
pub(crate) fn top_level(p: Node, body: Node) -> bool {
    todo!()
}

impl DeleteParagraphs {
    /// Run deletes the paragraphs (typed.rs delete_paragraphs_typed): targets
    /// resolve against the document as earlier operations left it, then go in
    /// document order without repeats, story by story (the body first, then
    /// headers and footers by part name). The revision core does the deletion
    /// (revise.Reviser.DeleteParagraphs); direct mode accepts exactly what it
    /// authored, joining through the workspace. A header's or footer's last
    /// paragraph keeps its mark, as the body's does: the story is left with
    /// an empty paragraph. In direct mode a paragraph wholly made by the plan
    /// is first given back the form track mode gives it (markPlanMade), so it
    /// goes as it does there: removed outright, never taking the previous
    /// paragraph's mark (rulings R2, R9). A last paragraph that takes the
    /// previous paragraph's mark takes its mark run properties too
    /// (adoptMark); joins in every story move the identity by the one rule
    /// (ruling B37).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// markRevisions are the children of a paragraph mark's w:rPr that are
/// not its formatting: the mark's own revision and its property record.
pub(crate) static MARK_REVISIONS: &'static [&'static str] = &["ins", "del", "moveFrom", "moveTo", "rPrChange"];

/// markFormatting returns the formatting children of paragraph p's mark
/// run properties (w:pPr/w:rPr), its revisions left out (markRevisions).
pub(crate) fn mark_formatting(p: Node) -> Vec<Node> {
    todo!()
}

/// adoptMark completes a tail deletion's adoption (revise.Adoption):
/// tail, the deleted last paragraph of its story, took prev's paragraph
/// mark and its paragraph properties (revise.Reviser.AdoptProperties);
/// it takes prev's mark run properties too, its own recorded in a
/// w:rPrChange (ruling B37: what remains has the previous paragraph's
/// content and properties, and P's mark formatting is not swapped for
/// L's). Accepting leaves exactly prev's mark formatting; rejecting
/// restores tail's. Nothing changes when the two are already the same.
pub(crate) fn adopt_mark(r: &docx_revise::Reviser, h: &Rc<ooxml_edit::Handle>, tail: impl Into<Option<Node>>, prev: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}
