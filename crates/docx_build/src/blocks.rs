use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Block is one block of document HTML: a paragraph or a table (exactly
/// one of the two is set).
#[derive(Clone, Default)]
pub struct Block {
    pub para: Option<Rc<Para>>,
    pub table: Option<Rc<Table>>,
}

/// Table is an HTML table as written: its rows in order and the style
/// read writes for it.
#[derive(Clone, Default)]
pub struct Table {
    pub css: String,
    pub rows: RefCell<Vec<Row>>,
}

/// Row is a table row: its cells in order and its style.
#[derive(Clone, Default)]
pub struct Row {
    pub css: String,
    pub cells: Vec<BuildCell>,
}

/// Cell is a table cell: its spans (1 when not written), its style and its
/// content, paragraphs and nested tables.
///
/// (Go: `Cell`)
#[derive(Clone, Default)]
pub struct BuildCell {
    pub css: String,
    pub colspan: i64,
    pub rowspan: i64,
    pub blocks: Vec<Block>,
}

/// Blocks splits document HTML items into paragraphs and tables, with the
/// paragraph rules of Paragraphs. Table structure must nest as HTML has
/// it: rows in a table, cells in a row, content in a cell.
pub fn blocks(items: &[docx_html::Item]) -> std::result::Result<Vec<Block>, gostd::Error> {
    todo!()
}

/// frame is an open table during collect: the blocks of the container it
/// sits in and the cell, if any, now open.
#[derive(Clone)]
pub(crate) struct Frame {
    pub(crate) table: Rc<Table>,
    pub(crate) in_cell: bool,
}

/// collect is Blocks; without tables, table structure is refused as
/// Paragraphs refuses it.
pub(crate) fn collect(items: &[docx_html::Item], tables: bool) -> std::result::Result<Vec<Block>, gostd::Error> {
    todo!()
}

/// structure applies one table token to the open tables.
pub(crate) fn structure(stack: &mut Vec<Frame>, container: &mut dyn FnMut() -> Vec<Block>, in_content: &mut dyn FnMut() -> bool, it: &docx_html::Item) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// span reads a colspan or rowspan: 1 when absent, else a count from 1 to
/// MaxGridColumns (a rowspan past the table's end stops at its last row).
pub(crate) fn span(name: &str, v: &docx_html::Opt<String>) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// maxRowspan bounds a rowspan as written (HTML's own limit).
pub(crate) const MAX_ROWSPAN: i64 = 65534;

/// checkPara refuses a paragraph open tag a new paragraph cannot carry.
pub(crate) fn check_para(a: &docx_html::ParaAttrs) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkAtom refuses content a new paragraph cannot carry; images only in
/// document HTML (create, which places them through Options.Image).
pub(crate) fn check_atom(a: &docx_html::Atom, document: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}
