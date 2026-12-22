use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// partFault is a fault found in a part other than the one being checked.
#[derive(Clone, Default)]
pub(crate) struct PartFault {
    pub(crate) part: String,
    pub(crate) message: String,
    pub(crate) els: Vec<Rc<Element>>,
}

impl Pkg {
    /// addAll appends part faults faults to the package findings.
    pub(crate) fn add_all(&self, faults: &[PartFault]) {
        todo!()
    }

    /// checkComments checks comments, their anchors and the comment extension
    /// parts, and returns the comment ids.
    pub(crate) fn check_comments(&mut self, main: &str, stories: &[Story]) -> std::collections::BTreeMap<String, bool> {
        todo!()
    }
}

/// hexValue parses v as hexadecimal, returning zero on failure.
pub(crate) fn hex_value(v: &str) -> u64 {
    todo!()
}

impl Pkg {
    /// checkStyles checks style definitions. References from stories to
    /// undefined styles are not checked: Word falls back to the default style,
    /// and the engine's comments name CommentText and CommentReference without
    /// defining them.
    pub(crate) fn check_styles(&mut self, main: &str) {
        todo!()
    }

    /// checkSections validates section header and footer references.
    pub(crate) fn check_sections(&self, main: &str) {
        todo!()
    }

    /// checkNumbering validates numbering definitions and references.
    pub(crate) fn check_numbering(&mut self, main: &str, numbered: &[String]) {
        todo!()
    }

    /// checkNotes validates footnote and endnote references and settings.
    pub(crate) fn check_notes(&mut self, main: &str, stories: &[Story]) {
        todo!()
    }
}
