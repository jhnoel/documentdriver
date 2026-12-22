use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// measureRels are the relationship types of the main document's parts
/// whose lengths read shows beside its own and the styles': headers,
/// footers, footnotes and endnotes.
pub(crate) static MEASURE_RELS: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes",
];

/// noteMeasureFaults notes, at each part read shows lengths from (the
/// main document, its styles, headers, footers and notes), every length
/// or percentage left out because its value is in no form its schema
/// type allows (view.MeasureFaults).
pub(crate) fn note_measure_faults(st: &docx_model::Document) {
    todo!()
}
