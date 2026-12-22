use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrStopRows is returned by ScanOptions.Row to end the band: Scan hands
    /// over no more rows but finishes the pass, so the Index is complete (used
    /// range, merges, hidden rows and the rest). It is never returned by Scan.
    pub fn err_stop_rows = "sheet: no more rows wanted"
}

gostd::sentinel! {
    /// ErrNotWorksheet is returned by Scan when the part's root element is not
    /// a SpreadsheetML worksheet (a chartsheet, a dialogsheet, a macrosheet,
    /// or anything else).
    pub fn err_not_worksheet = "sheet: the part is not a worksheet"
}

/// Problem is a class of content Scan skipped.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Problem(pub u8);

/// ProblemOrder: a row whose number is at or before the previous
/// row's, or a cell whose column is at or before the previous cell's in
/// its row. The row (with its cells) or the cell is skipped.
pub const PROBLEM_ORDER: Problem = Problem(1);

/// ProblemGrid: a row or cell whose r does not parse, is outside the
/// grid, or (for a cell) names another row; a merge whose ref does
/// not parse as an area. Skipped.
pub const PROBLEM_GRID: Problem = Problem(2);

/// ScanOptions say which rows Scan hands over and where problems go.
#[derive(Clone, Default)]
pub struct ScanOptions<'a> {
    /// From and To are the band: the rows handed to Row, 1-based and
    /// inclusive. When To is 0 or Row is nil no row is handed over and
    /// Scan only builds the Index.
    pub from: i64,
    pub to: i64,
    /// ColFrom and ColTo are the columns kept in Row.Cells, 1-based and
    /// inclusive; 0 and 0 keep all. Cells outside them still count for the
    /// Index (used range, anchors, shared masters).
    pub col_from: i64,
    pub col_to: i64,
    /// Row receives each row of the band that holds at least one kept
    /// cell, in document order (hidden rows are listed by
    /// Index.HiddenRows, whether or not they hold cells). Returning ErrStopRows ends the band;
    /// any other error stops Scan, which returns it.
    pub row: Option<Rc<dyn Fn(&Row) -> std::result::Result<(), gostd::Error> + 'a>>,
    /// Problem, when set, is told of each skipped row (col 0) or cell,
    /// with a short detail without document text. Merges report row 0.
    pub problem: Option<Rc<dyn Fn(Problem, i64, i64, &str) + 'a>>,
    /// SkimAfterBand reads the rows after To (unless Row ended the band
    /// with ErrStopRows) with the allocation-free xmlscan lexer instead of
    /// the tokenizer, only for the cells they hold, then tokenizes the
    /// rest of the part after sheetData as usual. The Index is then
    /// complete in Dimension, UsedRange, Merges, Hyperlinks,
    /// HiddenCols, StyledCols and the validation, extension list,
    /// conditional format and autoFilter spans; Rows, Row, HiddenRows,
    /// Masters, Master, Anchors and Ordered cover only the rows up to the
    /// first row after the band, and Problem is not told of anything in
    /// the rows after it. The rows after the band are not proved well
    /// formed (end tags are matched by depth, not by name). For a caller
    /// that wants the band's cells and the sheet's units, of a part
    /// already proved well formed. A namespace declaration in the rows
    /// after the band makes Scan tokenize the whole part again, without
    /// Row or Problem, and return that pass's Index.
    pub skim_after_band: bool,
}

gostd::sentinel! {
    /// errBandDone ends the tokenized part of a SkimAfterBand scan.
    pub(crate) fn err_band_done = "sheet: band done"
}

/// Scan reads the worksheet src in one streaming pass (tree.ScanString;
/// no tree is built) and returns its Index, handing the band's rows to
/// opt.Row on the way.
///
/// Errors: a *tree.SyntaxError (or another tokenizer error) when src is
/// not well-formed XML, ErrNotWorksheet when its root is not a
/// worksheet, or the error opt.Row returned. Malformed content inside a
/// well-formed sheet is never an error: it is skipped and reported to
/// opt.Problem.
///
/// Cost: one tokenizer pass over src, whatever the band; memory as the
/// package doc says. Rows after the band are still tokenized (merges and
/// the used range come after them), but their cells are not kept; with
/// SkimAfterBand they are lexed without allocating instead.
pub fn scan(src: &'static str, opt: &ScanOptions) -> std::result::Result<Rc<Index>, gostd::Error> {
    todo!()
}

/// worksheet
pub(crate) const D_ROOT: i64 = 1;

/// dimension, cols, sheetData, mergeCells, ...
pub(crate) const D_PART: i64 = 2;

/// row, col, mergeCell
pub(crate) const D_ROW: i64 = 3;

/// c
pub(crate) const D_CELL: i64 = 4;

/// v, f, is
pub(crate) const D_VALUE: i64 = 5;

/// is/t, is/r
pub(crate) const D_RUN: i64 = 6;

/// is/r/t
pub(crate) const D_RUN_T: i64 = 7;

/// collect is which field character data goes to.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Collect {
    #[default]
    CNone = 0,
    CV = 1,
    CF = 2,
    CIS = 3,
}

#[derive(Clone)]
pub(crate) struct Scanner<'a> {
    pub(crate) opt: ScanOptions<'a>,
    pub(crate) ix: Rc<Index>,
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) frames: Vec<Frame>,
    /// skip counts open elements inside a subtree being ignored.
    pub(crate) skip: i64,
    /// the root is a main-namespace worksheet
    pub(crate) root: bool,
    /// section is the dPart element being read ("" for none).
    pub(crate) section: String,
    /// The current row.
    pub(crate) row: Row,
    pub(crate) row_open: bool,
    /// the row is in the band and the band is not stopped
    pub(crate) emit: bool,
    /// the band is over (ErrStopRows, or no band)
    pub(crate) stopped: bool,
    /// rootAt is where the root's start tag begins; skimAt where the
    /// first row after the band begins (SkimAfterBand); shift is added to
    /// the offsets of what the tail pass of a skim records.
    pub(crate) root_at: i64,
    pub(crate) skim_at: i64,
    pub(crate) shift: i64,
    pub(crate) last_row: i64,
    pub(crate) last_col: i64,
    /// The current cell.
    pub(crate) cell: RawCell,
    pub(crate) cell_open: bool,
    /// the cell's column is kept
    pub(crate) keep: bool,
    pub(crate) into: Collect,
    pub(crate) v: TextAcc,
    pub(crate) f: TextAcc,
    pub(crate) is: TextAcc,
    pub(crate) act: ActiveSet,
}

impl ooxml_tree::Visitor for Scanner<'_> {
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

impl Scanner<'_> {
    /// Start handles a start-tag event, updating the scan state and returning any row or cell error.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// skipThis marks the element just pushed as the root of an ignored
    /// subtree.
    pub(crate) fn skip_this(&mut self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End handles an end-tag event, closing the current row, cell, or value element and returning any row error.
    pub fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf adds a text node to the current value, formula, or inline-string accumulator.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// problem reports a skipped item to the Problem callback, when one is set.
    pub(crate) fn problem(&self, p: Problem, row: i64, col: i64, detail: &str) {
        todo!()
    }

    /// startRow indexes a new row and prepares it for cells, skipping invalid or out-of-order rows.
    pub(crate) fn start_row(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// endRow closes the current row and delivers it to the Row callback, if any.
    pub(crate) fn end_row(&mut self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// startCell begins a cell, validating its address and recording its attributes, or skips a bad cell.
    pub(crate) fn start_cell(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// startFormula records a cell's formula type and attributes and resets its text accumulator.
    pub(crate) fn start_formula(&mut self, n: Node) {
        todo!()
    }

    /// endCell closes the current cell, indexing its shared master or anchor and its used range.
    pub(crate) fn end_cell(&mut self) {
        todo!()
    }

    /// col records the hidden and the styled column range of a cols/col
    /// element, clamped to the grid.
    pub(crate) fn col(&self, n: Node) {
        todo!()
    }

    /// merge records a mergeCell element's ref as a merged range, reporting an unparsable ref.
    pub(crate) fn merge(&self, n: Node) {
        todo!()
    }
}

/// attr returns the named attribute's value, or an empty string when it is absent.
pub(crate) fn attr(n: Node, name: &str) -> String {
    todo!()
}

/// positive is a positive integer attribute, or 0.
pub(crate) fn positive(s: &str) -> i64 {
    todo!()
}

/// Head reads only the start of worksheet src, up to sheetData, and
/// returns its stored dimension@ref (ok false when there is none). It is
/// what the workbook summary needs of each sheet, without tokenizing the
/// cells. The error is the tokenizer's for malformed XML before sheetData,
/// or ErrNotWorksheet.
pub fn head(src: &str) -> std::result::Result<Option<String>, gostd::Error> {
    todo!()
}

/// HeadInfo is what ReadHead finds before sheetData: the stored
/// dimension and the first sheetView's pane, as stored (the caller
/// derives facts from them).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeadInfo {
    /// Dimension is dimension@ref; HasDimension whether there is one.
    pub dimension: String,
    pub has_dimension: bool,
    /// View is true when the worksheet has a sheetView (the first one
    /// inside sheetViews); ViewTopLeft its topLeftCell ("" when absent).
    pub view: bool,
    pub view_top_left: String,
    /// Pane is true when that sheetView has a pane; XSplit, YSplit and
    /// PaneState are its attributes as stored ("" when absent).
    pub pane: bool,
    pub x_split: String,
    pub y_split: String,
    pub pane_state: String,
}

/// ReadHead reads only the start of worksheet src, up to sheetData: the
/// stored dimension and the first sheetView's topLeftCell and pane. The
/// error is the tokenizer's for malformed XML before sheetData, or
/// ErrNotWorksheet.
pub fn read_head(src: &'static str) -> std::result::Result<HeadInfo, gostd::Error> {
    todo!()
}

gostd::sentinel! {
    pub(crate) fn err_head_done = "sheet: head read"
}

/// headScanner is ReadHead's visitor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct HeadScanner {
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) frames: Vec<Frame>,
    pub(crate) skip: i64,
    pub(crate) root: bool,
    pub(crate) info: HeadInfo,
}

impl ooxml_tree::Visitor for HeadScanner {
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

impl HeadScanner {
    /// Start handles a start-tag event, seeking the worksheet root, dimension, or sheetData.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End handles an end-tag event, popping the current frame and namespace.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf ignores a leaf node and returns nil.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
