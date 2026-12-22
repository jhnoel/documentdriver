use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// dxfRootRel returns the SpreadsheetML root element of the parts a
/// workbook reaches through a relationship of type rel that can hold an
/// ST_DxfId attribute (the schema's roots whose content reaches one:
/// TestDxfAttrsFromSchema), and false for every other type. A macro
/// sheet is a worksheet.
pub(crate) fn dxf_root_rel(rel: &str) -> Option<String> {
    todo!()
}

/// DxfRef is one ST_DxfId attribute in a part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DxfRef {
    /// Part is the part's name; Element and Attr the element's and the
    /// attribute's local names; Value the attribute's value as stored
    /// (decoded).
    pub part: String,
    pub element: String,
    pub attr: String,
    pub value: String,
    /// Sqref is a cfRule's conditionalFormatting sqref as stored, "" for
    /// another element.
    pub sqref: String,
}

impl DxfRef {
    /// What names what holds the reference, in plan terms: "a conditional
    /// format", "a table", "a table style", "a sort", "a filter" or "a pivot
    /// table".
    pub fn what(&self) -> String {
        todo!()
    }
}

/// dxfScan is the tree.Scan visitor of scanDxfRefs: it reports every
/// ST_DxfId attribute of an element in a SpreadsheetML main namespace
/// (Transitional or Strict), with the sqref of the conditionalFormatting
/// it is in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct DxfScan {
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) part: String,
    pub(crate) sqref: String,
    pub(crate) refs: Vec<DxfRef>,
}

impl ooxml_tree::Visitor for DxfScan {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl DxfScan {
    /// Start records the element's ST_DxfId attributes.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End pops the element's namespace declarations.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf ignores text and other leaves.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// scanDxfRefs returns the ST_DxfId attributes of src, the text of part,
/// in document order, read with tree.ScanString (no tree, so a
/// worksheet's sheetData is never parsed); a text without "xfId" holds
/// none and is not tokenised. ok is false when src is not well formed:
/// the caller skips the part, since no consumer can read a reference
/// from it (contract §10: a defect elsewhere never blocks an op).
pub(crate) fn scan_dxf_refs(part: &str, src: &str) -> Option<Vec<DxfRef>> {
    todo!()
}

/// sheetDxfRefs returns the ST_DxfId attributes of open sheet s as the
/// plan's edits leave it: its top-level elements other than sheetData
/// (which holds none), the overlay's in place of the base's, between
/// the base's own root start and end tags (so in the scope of its
/// declarations). ok is false when they are not well formed.
pub(crate) fn sheet_dxf_refs(s: &Sheet) -> Option<Vec<DxfRef>> {
    todo!()
}

impl Workspace {
    /// partDxfRefs returns the ST_DxfId attributes of part name as the plan
    /// has left it: an open sheet through sheetDxfRefs, any other part
    /// through partText. ok is false for a part that cannot be read or is
    /// not well formed. A read past the package's limits is an error
    /// (opc.ErrLimit), never a skipped part.
    pub(crate) fn part_dxf_refs(&self, name: &str) -> std::result::Result<Option<Vec<DxfRef>>, gostd::Error> {
        todo!()
    }

    /// partText calls fn with the text of part name, a part no sheet holds
    /// open, as the plan has left it: a part the plan changed or added from
    /// its current bytes, any other from its original string, forgotten
    /// after fn returns (opc.Part.Forget), so a pass over every worksheet
    /// holds one at a time. It reports false, without calling fn, for a
    /// part that cannot be read; a read past the package's limits is an
    /// error (opc.ErrLimit).
    pub(crate) fn part_text_(&self, name: &str, fn_: &mut dyn FnMut(&str)) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}

/// limitErr returns err when it is the package's read limit
/// (opc.ErrLimit), and nil for any other read error (the part is
/// skipped).
pub(crate) fn limit_err(err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Workspace {
    /// dxfRefs calls fn with every ST_DxfId attribute of the parts the
    /// workbook reaches through relationships that can hold one
    /// (dxfRootRel), part by part in part key order, each part's in document
    /// order. A part that cannot be read is skipped (partDxfRefs); the
    /// package's read limits are an error.
    pub(crate) fn dxf_refs(&self, fn_: &mut dyn FnMut(&DxfRef)) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// dxfScanFrom returns the dxfs indexes of at least from that a
    /// reference in the workbook names, each with the first reference
    /// naming it (dxfRefs order).
    pub(crate) fn dxf_scan_from(&self, from: i64) -> std::result::Result<std::collections::BTreeMap<i64, DxfRef>, gostd::Error> {
        todo!()
    }
}

/// DxfTaken is WithDxf's error for a format it would append at index ID
/// of the dxfs list when a reference the workbook already holds (Ref)
/// names that index: the reference would take the plan's format
/// (ruling C13). The op refuses with unreadable_target at the rule's
/// dxf.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DxfTaken {
    pub id: i64,
    pub ref_: DxfRef,
}

impl gostd::ErrorValue for DxfTaken {
    fn message(&self) -> String {
        todo!()
    }
}

impl Styles {
    /// dxfNamedAt returns *DxfTaken when a reference the workbook holds
    /// names dxfs index id, the index WithDxf is about to append at. The
    /// plan's first append scans the workbook once (dxfScanFrom from id, the
    /// end of the list as the input had it) and keeps the result; a later
    /// append that hits it scans again, so a reference the plan has removed
    /// since no longer blocks, and keeps the new result.
    pub(crate) fn dxf_named_at(&self, id: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// dxfNamedSet is the result of the plan's scan for references at or
/// past the end of the dxfs list (dxfNamedAt).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DxfNamedSet {
    /// done is set once the scan has run; from is the index it started
    /// at and ids what it found.
    pub(crate) done: bool,
    pub(crate) from: i64,
    pub(crate) ids: std::collections::BTreeMap<i64, DxfRef>,
}
