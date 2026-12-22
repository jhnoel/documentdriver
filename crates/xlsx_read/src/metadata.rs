use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Metadata is what read needs of xl/metadata.xml: for each cellMetadata
/// block (a cell's cm is 1-based into them), whether it marks a dynamic
/// array.
///
/// The chain ([MS-XLSX] §2.6.x; brief "Format facts"):
/// cellMetadata/bk[cm-1]/rc@t is a 1-based index into
/// metadataTypes/metadataType; when that type's name is "XLDAPR",
/// rc@v is a 0-based index into the futureMetadata element whose
/// name is "XLDAPR", whose bk[v]/extLst/ext/xda:dynamicArrayProperties
/// has fDynamic ("1" or "true" is dynamic). The xda namespace is
/// http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Metadata {
    /// dynamic[i] is the answer for cm i+1: 1 dynamic, 0 not dynamic
    /// (a CSE array or another kind of metadata), -1 the chain does not
    /// resolve.
    pub(crate) dynamic: Vec<i8>,
}

/// parseMetadata reads a parsed metadata part. It fails only when root
/// is not <metadata> in a main namespace; any broken link of the chain
/// makes that block -1.
pub(crate) fn parse_metadata(doc: Document) -> std::result::Result<Rc<Metadata>, gostd::Error> {
    todo!()
}

impl Metadata {
    /// ArrayKind is the kind of the t="array" formula whose anchor has cell
    /// metadata cm:
    ///
    ///     cm == 0                      model.CSE (no metadata: a legacy array)
    ///     block resolves, fDynamic     model.Dynamic
    ///     block resolves, not dynamic  model.CSE
    ///     m nil, cm out of range, or   model.UnknownArray (the caller notes it,
    ///       the chain broken             NoteArray)
    ///
    /// Brief: dynamic vs CSE comes from the metadata, never from
    /// formula.IsDynamicArray.
    pub fn array_kind(&self, cm: i64) -> xlsx_model::ArrayKind {
        todo!()
    }
}

impl Book {
    /// Metadata returns the workbook's metadata part, parsed on first use
    /// (the workbook's RelSheetMetadata target). It is nil when there is
    /// none, or when it is unreadable (a NotePart note).
    pub fn metadata(&self) -> Option<Rc<Metadata>> {
        todo!()
    }
}

/// dynamicBlock resolves one XLDAPR futureMetadata block, or returns -1.
pub(crate) fn dynamic_block(bk: Node) -> i8 {
    todo!()
}

/// metadataBlock follows each rc link; any broken link makes it unknown.
pub(crate) fn metadata_block(bk: Node, types: &[String], future: &[i8]) -> i8 {
    todo!()
}
