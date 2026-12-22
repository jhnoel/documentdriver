use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// AddPart adds a new part name holding empty, with content type ct and a
    /// relationship of type rel from the main document part (a numbering part,
    /// a header or footer, the comment parts), and returns the relationship's
    /// id (the one RelID gives). It declares what it changes: the part, the
    /// content types stream and the main document's relationships part. It
    /// refuses up front, before any change, when the content types stream
    /// cannot register a part (opc.ErrContentTypes) or the name is taken. A
    /// name for a part that may occur more than once comes from PartName.
    pub fn add_part(&self, rel: &str, ct: &str, name: &str, empty: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// AddPartFrom is AddPart with the part's bytes and the relationship from
    /// part source (a header's picture is related from the header).
    pub fn add_part_from(&self, source: &str, rel: &str, ct: &str, name: &str, data: &[u8]) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// RelateFrom adds a relationship of type rel from part source to the
    /// existing part name and returns its id, declaring source's
    /// relationships part.
    pub fn relate_from(&self, source: &str, rel: &str, name: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

/// relTarget is the relationship target of part name from part source:
/// relative when name is in source's directory or below it, else the
/// absolute part name.
pub(crate) fn rel_target(source: &str, name: &str) -> String {
    todo!()
}
