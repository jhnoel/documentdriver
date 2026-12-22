use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// TextSet is text.set: the object's text body is made to show HTML, in
/// the grammar the read view emits; a:bodyPr and a:lstStyle are kept, and
/// paragraphs and runs the HTML leaves unchanged keep their bytes (see
/// internal/pptx/ops/text). A shape without a text body gets one; connectors
/// and pictures cannot hold text. With Cell set the target is that cell
/// of the table frame at Target: its a:txBody is written the same way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextSet {
    pub slide: String,
    pub target: String,
    pub cell: CellAt,
    pub html: String,
    /// Delete lists the equations HTML leaves out, by address
    /// (slide3/s17/equation:1).
    pub delete: Vec<String>,
}

impl Op for TextSet {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl TextSet {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }

    /// apply makes the target object's text body show the operation's HTML.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Tx {
    /// followEquations records what an html SetAt accepted did to the
    /// equations of the text at the address at (named ats in the html):
    /// the input's number of each equation it keeps, in their new order,
    /// and each one del deleted under the number the input gave it
    /// (contract section 4: deleted lists addresses as the input addressed
    /// them), however earlier operations of the plan renumbered them.
    pub(crate) fn follow_equations(&self, at: &str, html: &str, ats: &[String], del: &[String]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// markMade records ref, an object the plan created, as made by the
    /// plan, and with deep every object inside it (the copy of a group).
    pub(crate) fn mark_made(&self, ref_: &pptx_ops_edit::Ref, deep: bool) {
        todo!()
    }

    /// isMade reports whether the plan created the object at ref: by an
    /// object operation (markMade), or on a slide slide.duplicate or
    /// slide.add made.
    pub(crate) fn is_made(&self, ref_: &pptx_ops_edit::Ref) -> bool {
        todo!()
    }

    /// DeletedEquations returns the addresses of the equations the plan's
    /// text.set operations deleted (slide3/s17/equation:2, as read showed
    /// them before the operation), in order.
    pub fn deleted_equations(&self) -> Vec<String> {
        todo!()
    }
}

/// placeholderError classifies text.set's refusals of placeholders under
/// the contract (section 7): a data-ref or delete entry that names no
/// equation is not_found at the html or at the entry, and an html that
/// leaves equations out without listing them in delete is
/// operation_failed at the html, detail listing them. Other errors are
/// returned as they are.
pub(crate) fn placeholder_error(err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// TextReplace is text.replace: Find replaced by With in the object's text
/// body, in the run where each match starts, keeping its formatting. More
/// than one match is an error unless All is set. With Cell set the target
/// is that cell of the table frame at Target.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextReplace {
    pub slide: String,
    pub target: String,
    pub cell: CellAt,
    pub find: String,
    pub with: String,
    pub all: bool,
    /// Occurrence picks one match, counting from 1; 0 means the only one.
    pub occurrence: i64,
}

impl Op for TextReplace {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl TextReplace {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }

    /// apply replaces the selected text in the target object's text body.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// replaceErr places a text.replace failure on the text at (the
/// object's or cell's address as a plan writes it) at its field: an
/// occurrence past the last match at occurrence and no match at select
/// (not_found), a match that crosses what cannot be replaced in place at
/// select, and a target without text at at.
pub(crate) fn replace_err(at: &str, err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// textAddr returns the address of a text operation's target as a plan
/// writes it: the object (slide3/s17), or its table cell
/// (slide3/s17/row:2/cell:1).
pub(crate) fn text_addr(h: &pptx_ops_edit::Handle, cell: CellAt) -> String {
    todo!()
}
