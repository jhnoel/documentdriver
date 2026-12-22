use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Parts are the texts Guard checks, read by Apply: the edited sheet's
/// relationship types, its drawing part, its legacy VML drawing and
/// comments parts, its threaded comments part, every pivot cache
/// definition and every external link part of the workbook ("" or nil
/// for none).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Parts {
    pub sheet_rel_types: Vec<String>,
    pub drawing: String,
    pub vml: String,
    pub comments: String,
    pub threaded_comments: String,
    pub pivot_caches: Vec<String>,
    pub external_links: Vec<String>,
}

/// Guard refuses e when it would cut or move a construct on the refused
/// list that lives outside the sheet's own XML (each a *Refused naming
/// it): a pivot table on the sheet (a pivotTable relationship type in
/// SheetRelTypes) or a pivot cache whose worksheetSource names the sheet
/// at or after the point; drawing anchors (xdr:from/xdr:to rows or
/// columns) at or after the point; VML anchors (x:Anchor, x:Row,
/// x:Column) and comments (comment@ref, threaded comment@ref) at or
/// after the point; an external link part whose sheetNames list the
/// sheet. Nothing at or after the point is never a refusal.
pub fn guard(p: &Parts, sheet: &str, e: &xlsx_formula::Edit) -> std::result::Result<(), gostd::Error> {
    todo!()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct GuardVisitor {
    pub(crate) kind: String,
    pub(crate) sheet: String,
    pub(crate) edit: xlsx_formula::Edit,
    pub(crate) stack: Vec<String>,
    pub(crate) text: String,
    pub(crate) hit: bool,
}

impl ooxml_tree::Visitor for GuardVisitor {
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

impl GuardVisitor {
    /// rows reports whether the edit inserts or deletes rows.
    pub(crate) fn rows(&self) -> bool {
        todo!()
    }

    /// rangeHit reports whether reference s reaches the edit point, erroring on a bad reference.
    pub(crate) fn range_hit(&self, s: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// Start records whether an element of the visited part reaches the edit point.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End records whether a drawing or VML anchor coordinate reaches the edit point.
    pub fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf accumulates text-node content for a later anchor check.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// coordinate records an anchor coordinate at or after the edit point, erroring when invalid.
    pub(crate) fn coordinate(&mut self, s: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
