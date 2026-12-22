use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Dangling is what the input's worksheets name past the cellXfs list,
/// as the integrity check found it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dangling {
    /// XF holds each cellXfs index past the list that a cell, row or
    /// column style names.
    pub xf: RefCell<std::collections::BTreeMap<i64, bool>>,
    /// XFMore is set when a worksheet names more distinct such indices
    /// than the check keeps by value: every index past the list may be
    /// named.
    pub xf_more: bool,
}

impl Workspace {
    /// SetDangling sets the source of the input's dangling indices: fn is
    /// called at most once, at the plan's first cellXfs append. Without one
    /// (a workspace no plan runs on) no append is refused for it.
    pub fn set_dangling(&self, fn_: Rc<dyn Fn() -> Dangling>) {
        todo!()
    }
}

impl Styles {
    /// xfNamedAt returns *Unreadable when a cell, row or column style of the
    /// workbook as the plan has left it names cellXfs index id, the index
    /// apply is about to append at. The first call records the input's
    /// dangling indices (danglingFn) and the list's length then (the
    /// input's); an id they do not name passes, and one they name (or may)
    /// is judged by a scan of the worksheets as they are now, whose result
    /// replaces the record.
    pub(crate) fn xf_named_at(&self, id: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Workspace {
    /// xfScanFrom returns the cellXfs indices of at least from that a cell,
    /// row or column style of a worksheet names, as the plan has left the
    /// worksheets (an open sheet's current text, Sheet.Text; any other's
    /// through partText), each with the first place naming it in tab order
    /// ("style 5 at Budget!A1"). A worksheet that cannot be read or is not
    /// well formed is skipped: nothing reads a style from it.
    pub(crate) fn xf_scan_from(&self, from: i64) -> std::result::Result<std::collections::BTreeMap<i64, String>, gostd::Error> {
        todo!()
    }
}

/// xfScan is the tree.Scan visitor of xfScanFrom over one worksheet: it
/// records each cellXfs index of at least from that a c or row s, or a
/// col style, of the SpreadsheetML main namespace names, with the first
/// place naming it, in the integrity check's words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct XfScan {
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) sheet: String,
    pub(crate) from: i64,
    pub(crate) row: i64,
    pub(crate) named: std::collections::BTreeMap<i64, String>,
}

impl ooxml_tree::Visitor for XfScan {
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

impl XfScan {
    /// scan scans src, keeping what it found only when src is well formed.
    pub(crate) fn scan(&mut self, src: &str) {
        todo!()
    }

    /// Start records the style an element names.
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
