use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Renumber returns b and f with the Character and Paragraph rows
/// numbered as Visio writes them: in text order from 0, a new row
/// where the format changes from the run (or paragraph) before, so
/// each row covers one contiguous stretch and no row is used twice.
/// A run before any cp marker (CP -1) and a paragraph before any pp
/// marker (PP -1) take row 0, as Visio reads them.
///
/// LibreOffice's Visio import (libvisio VSDXMLParserBase::readText)
/// applies a shape's rows by character counts in row order, not by the
/// markers, so a row used for two stretches, or rows out of order in
/// the text, put formatting on the wrong characters; every Visio-
/// authored text of the corpus is numbered this way
/// (docs/vsdx-design.md, Text runs). Field and break runs are runs
/// like any other. b is not changed; the returned body shares no
/// slices with it.
pub fn renumber(b: &Body, f: &Formats) -> (Body, Formats) {
    todo!()
}
