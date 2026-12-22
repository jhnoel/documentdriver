use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DuplicateSheetXML returns a worksheet's text (src, as edit.Sheet.Text
/// gives it) as its copy stores it: every sheetView of the sheetViews
/// before sheetData loses tabSelected (the copy's tab is not selected;
/// the source keeps its own), sheetPr loses codeName (a code name is
/// unique in a workbook; Excel gives a sheet without one a name of its
/// own when it needs one), and every per-object GUID outside sheetData
/// is replaced by a fresh one from guid (an ids.Source's GUID): the uid
/// attributes of Excel's revision namespaces (xr:uid, xr2:uid, xr3:uid,
/// on the worksheet, autoFilter, dataValidation, hyperlink,
/// sparklineGroup and any other element), the id of an x14:cfRule and
/// the text of an x14:id. One source GUID gets one fresh GUID, so a main
/// rule's x14:id and the x14:cfRule it names still match; braces and
/// their absence are kept. Other GUIDs (an ext's uri, which names the
/// extension; a customSheetView's guid, which the workbook's custom view
/// of the same guid owns) stay. Nothing else changes: sheetData's bytes
/// are copied as they are and never scanned, so the cost is the rest of
/// the sheet plus one copy. Errors: markup the tokenizer refuses.
pub fn duplicate_sheet_xml(src: &str, guid: Rc<dyn Fn() -> String>) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// sheetDataSpan returns the byte span of the worksheet's sheetData
/// element in src (a child of the root, by local name), or -1, -1 when
/// it has none. The walk reads only the root's start tag and skips each
/// child whole. Errors: markup xmlscan cannot lex, and an element that
/// does not close.
pub(crate) fn sheet_data_span(src: &str) -> std::result::Result<(i64, i64), gostd::Error> {
    todo!()
}

/// dupVisitor is DuplicateSheetXML's tree.Scan visitor over the sheet
/// without its sheetData: it collects the tag and text edits the copy
/// needs, at offsets of src.
#[derive(Clone)]
pub(crate) struct DupVisitor {
    pub(crate) src: String,
    /// where sheetData was: views and sheetPr only before it
    pub(crate) data_at: i64,
    pub(crate) ns: ooxml_tree::NSStack,
    /// local names of the open elements
    pub(crate) path: Vec<String>,
    /// inside an x14:id
    pub(crate) in_id: bool,
    pub(crate) guids: GuidMap,
    pub(crate) edits: Vec<ooxml_xmlscan::Edit>,
}

impl ooxml_tree::Visitor for DupVisitor {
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

impl DupVisitor {
    /// Start edits element n's start tag when it carries a codeName or
    /// tabSelected to drop or a GUID to replace, and notes an x14:id.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End closes element n.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf replaces the GUID an x14:id holds (its text, spaces around it
    /// kept).
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// guidMap gives each GUID of a copied sheet one fresh GUID from next,
/// so that references between two copied objects stay paired.
#[derive(Clone)]
pub(crate) struct GuidMap {
    pub(crate) next: Rc<dyn Fn() -> String>,
    pub(crate) m: std::collections::BTreeMap<String, String>,
}

impl GuidMap {
    /// fresh returns the fresh GUID for old, in old's form (braced or bare),
    /// and false when old is not a GUID (8-4-4-4-12 hex digits, optionally
    /// in braces), which stays as it is. Case does not tell GUIDs apart.
    pub(crate) fn fresh(&mut self, old: &str) -> Option<String> {
        todo!()
    }
}

/// isGUID reports whether s is a GUID's 36 characters: hex digits in
/// groups of 8, 4, 4, 4 and 12, joined by hyphens.
pub(crate) fn is_guid(s: &str) -> bool {
    todo!()
}

/// DuplicateNameText returns the formula of a sheet-scoped defined name
/// of sheet from as its copy on sheet to stores it: every reference
/// qualified by from alone (Budget!A1, 'Budget'!$A$1:$C$9, Budget!Name)
/// names to instead, so that the copy's print area, filter range and
/// other names point at the copy, as Excel copies them. A 3-D span
/// (Jan:Budget!A1), a reference to another workbook and text in strings
/// stay as they are. ok is false when text does not lex cleanly
/// (formula.Validate) and names from in its bytes, and when the rewrite
/// would not read back as the same references (the caller refuses);
/// text that does not lex and does not name from is returned as it is.
pub fn duplicate_name_text(text: &str, from: &str, to: &str) -> Option<String> {
    todo!()
}
