use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrMergeCut: deleting the rows or columns would remove the cell
    /// that holds a merged region while the region reaches past them, so
    /// what the remaining part shows is not determined.
    pub fn err_merge_cut = "the change cuts a merged cell"
}

gostd::sentinel! {
    /// ErrLastLine: a table keeps at least one row and one column.
    pub fn err_last_line = "a table keeps at least one row and one column"
}

/// Line is a table's row or column axis.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum Line {
    #[default]
    Rows = 0,
    Columns = 1,
}

impl Line {
    /// String returns "row" or "column".
    pub fn string(self) -> String {
        todo!()
    }
}

/// maxEMU is the largest ST_PositiveCoordinate, the frame's a:ext cx and
/// cy, and the largest ST_Coordinate (a:ST_CoordinateUnqualified), a row's
/// height or a column's width; minCoord is the smallest ST_Coordinate
/// (internal/ooxml/schema, dml_table.go).
pub(crate) const MAX_EMU: i64 = 27273042316900;

pub(crate) const MIN_COORD: i64 = -27273042329600;

/// SizeError is a table size outside the range its schema type allows:
/// a stored row height, column width or frame size (Stored, wrapped in
/// ErrTableUnreadable: the table cannot be edited along that axis), or
/// the frame size an edit would write. Sizes are EMU; Describe words the
/// error in a plan's units.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SizeError {
    /// "column 2's width", "the table's height"
    pub what: String,
    /// the size, exact up to float64 when it overflows int64
    pub emu: f64,
    pub min: f64,
    pub max: f64,
    pub stored: bool,
}

impl gostd::ErrorValue for SizeError {
    fn message(&self) -> String {
        todo!()
    }
}

impl SizeError {
    /// Describe words the error with length formatting each size in a
    /// plan's units.
    pub fn describe(&self, length: &mut dyn FnMut(f64) -> String) -> String {
        todo!()
    }
}

/// extent returns "width" for columns, "height" for rows.
pub(crate) fn extent(l: Line) -> String {
    todo!()
}

/// checkSizes refuses an edit along l of a branch whose stored sizes
/// along l leave their schema range: a row height or column width
/// outside ST_Coordinate, or a frame size outside ST_PositiveCoordinate
/// (ErrTableUnreadable with a *SizeError).
pub(crate) fn check_sizes(b: &TableBranch, l: Line) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// tableBranch is one mc:AlternateContent branch of a table frame, read
/// before an edit: the frame, its a:tbl, the grid, the frame's a:ext and
/// its size.
#[derive(Clone, Debug)]
pub(crate) struct TableBranch {
    pub(crate) frame: Node,
    pub(crate) tbl: Option<Node>,
    pub(crate) ext: Option<Node>,
    pub(crate) grid: pptx_derive::Table,
    /// the a:tr and a:gridCol elements, in order
    pub(crate) rows: Vec<Node>,
    pub(crate) cols: Vec<Node>,
    pub(crate) cx: pptx_derive::EMU,
    pub(crate) cy: pptx_derive::EMU,
}

impl Workspace {
    /// tableBranches resolves the table frame at ref in every branch and
    /// reads each branch's grid. Every part of the grid (widths, heights,
    /// cells) and the frame's size must be readable, since an edit changes
    /// them all: ErrTableUnreadable otherwise. ErrNoObject for an object that
    /// is not a table.
    pub(crate) fn table_branches(&self, ref_: &Ref) -> std::result::Result<(Vec<TableBranch>, Vec<Node>), gostd::Error> {
        todo!()
    }
}

impl TableBranch {
    /// count returns the number of rows or columns of the branch.
    pub(crate) fn count(&self, l: Line) -> i64 {
        todo!()
    }
}

/// span returns a cell's span along l: rowSpan for rows, gridSpan for
/// columns.
pub(crate) fn span(c: pptx_derive::TableCell, l: Line) -> i64 {
    todo!()
}

/// spanAttr is the attribute holding a cell's span along l.
pub(crate) fn span_attr(l: Line) -> String {
    todo!()
}

/// anchor is a cell that holds a merged region along an axis: its
/// position (0-based, along the axis and across it) and its spans.
///
/// (Go: `anchor`)
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct AnchorInner {
    pub(crate) cell: pptx_derive::TableCell,
    /// index along the axis edited, and across it
    pub(crate) along: i64,
    pub(crate) over: i64,
    /// span along the axis, span across it
    pub(crate) span: i64,
    pub(crate) cross: i64,
}

/// anchors returns the cells of g that span more than one line along l
/// (and are not themselves merged away).
pub(crate) fn anchors(g: &pptx_derive::Table, l: Line) -> Vec<AnchorInner> {
    todo!()
}

/// LineIDs gives the fresh a16:rowId and a16:colId values of an edit: a
/// 32-bit value for a key, the same value for the same key within a
/// transaction (derived from the transaction's ids.Source). InsertLines
/// keys each value by the table, the axis, the new line's place among
/// the lines inserted and an attempt number, so that the ids a table
/// gets do not depend on what other operations of the plan minted.
pub type LineIDs = Rc<dyn Fn(&str) -> u32>;

impl Workspace {
    /// InsertLines inserts count empty rows (or columns) into the table frame
    /// at ref, before or after line at (1-based), in every branch, and
    /// declares the frame as the plan's target.
    ///
    /// Each new row copies row at's a:tr (its height and attributes, every
    /// cell's a:tcPr) and each new column copies, in every row, the cell in
    /// column at, with the a:gridCol's width; every new cell's text body
    /// keeps its a:bodyPr, a:lstStyle and its first paragraph's a:pPr and
    /// a:endParaRPr and loses all text (a cell without one gets an empty
    /// a:txBody). New cells lose their spans and merge flags, except where
    /// the insertion falls strictly inside a merged region: the anchor's span
    /// grows by count and the new cells it covers are merged into it (vMerge,
    /// hMerge). The frame's a:ext grows by the new lines' size. A copied
    /// a16:rowId or a16:colId gets a new value from ids, unique in the table
    /// (unusedID).
    pub fn insert_lines(&self, ref_: &Ref, l: Line, at: i64, count: i64, after: bool, ids: &mut dyn FnMut(&str) -> u32) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// unusedID returns the first of candidate(0), candidate(1), ... that
/// used does not hold. Earlier operations of the plan probed the same keys
/// (a key names the table, the axis and the new line's place, not the
/// operation, so that an operation's ids depend only on the table it
/// edits), so the probe runs past every id the table holds; should the
/// hashed candidates all be taken, the first unused value after the last
/// one is returned, which exists while the table holds fewer than 2^32
/// ids.
pub(crate) fn unused_id(used: &std::collections::BTreeMap<u32, bool>, candidate: &mut dyn FnMut(i64) -> u32) -> u32 {
    todo!()
}

impl Workspace {
    /// insertBranch is InsertLines on one branch; at is 0-based.
    pub(crate) fn insert_branch(&self, h: &ooxml_edit::Handle, part: &str, b: &TableBranch, l: Line, at: i64, count: i64, after: bool, next: &mut dyn FnMut() -> std::result::Result<u32, gostd::Error>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// mergeFlags returns the merge flags of a new cell inside a region along
/// l: "v" (vMerge) or "h" (hMerge) for the region's first line across
/// the axis, "hv" for the others.
pub(crate) fn merge_flags(l: Line, first: bool) -> String {
    todo!()
}

/// grown returns the frame's size along l once count new lines of size
/// each are added. Sizes are float64: checkSizes bounds the stored ones,
/// so the sum is exact wherever it is in range.
pub(crate) fn grown(b: &TableBranch, l: Line, size: pptx_derive::EMU, count: i64) -> f64 {
    todo!()
}

/// resize sets the frame's a:ext along l to v, refusing a size outside
/// ST_PositiveCoordinate (a *SizeError).
pub(crate) fn resize(h: &ooxml_edit::Handle, b: &TableBranch, l: Line, v: f64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// usedLineIDs adds the a16:rowId and a16:colId values the branch holds
/// to used.
pub(crate) fn used_line_ids(b: &TableBranch, used: &mut std::collections::BTreeMap<u32, bool>) {
    todo!()
}

/// lineID returns the a16:rowId or a16:colId of a row or grid column
/// (in its a:extLst), or nil.
pub(crate) fn line_id(e: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

impl Workspace {
    /// freshID gives the copied row or grid column e a new a16 id (local
    /// rowId or colId), when it has one.
    pub(crate) fn fresh_id(&self, h: &ooxml_edit::Handle, e: impl Into<Option<Node>>, local: &str, next: &mut dyn FnMut() -> std::result::Result<u32, gostd::Error>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// emptyCell makes the new cell tc empty: no spans or merge flags but
    /// flags ("v", "h" or "hv", the merge it falls inside), its a:extLst
    /// removed, its text body reduced to the first paragraph's a:pPr and
    /// a:endParaRPr after a:bodyPr and a:lstStyle; a cell without a text body
    /// gets an empty one, first in the cell as CT_TableCell orders it.
    pub(crate) fn empty_cell(&self, h: &ooxml_edit::Handle, part: &str, tc: impl Into<Option<Node>>, flags: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// newCellBody gives the new cell tc an empty text body, first in the
    /// cell.
    pub(crate) fn new_cell_body(&self, part: &str, tc: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// insertFragment parses layout (a format with %[1]s for the DrawingML
    /// prefix of in, "a:" or "" for a default namespace) in the scope of in
    /// and inserts it before before, or at the end of in when before is nil.
    pub(crate) fn insert_fragment(&self, part: &str, in_: Node, before: impl Into<Option<Node>>, layout: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// DeleteLines deletes count rows (or columns) of the table frame at ref
    /// from line at (1-based), in every branch, and declares the frame as the
    /// plan's target. A region merged across the deleted lines and others
    /// loses the deleted ones from its span; a region whose anchor cell is
    /// deleted while it reaches past the deleted lines is refused
    /// (ErrMergeCut), and so is deleting every row or column (ErrLastLine).
    /// The frame's a:ext shrinks by the deleted lines' size, or becomes the
    /// remaining lines' size when it is smaller than the deleted ones
    /// (shrunk).
    pub fn delete_lines(&self, ref_: &Ref, l: Line, at: i64, count: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// checkCut refuses deleting lines [lo, lo+count) along l when a merged
/// region's anchor is among them while the region reaches past them.
pub(crate) fn check_cut(g: &pptx_derive::Table, l: Line, lo: i64, count: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// deleteBranch is DeleteLines on one branch, checked by checkCut; lo is
/// 0-based.
pub(crate) fn delete_branch(h: &ooxml_edit::Handle, b: &TableBranch, l: Line, lo: i64, count: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// shrunk returns the frame's size along l once lines [lo, hi) are
/// deleted: smaller by their size, or, when the frame is smaller than
/// the deleted lines (a frame smaller than its grid, as Google Slides
/// writes), the size of the lines that remain, since PowerPoint lays a
/// table out at least as large as its grid.
///
/// The sums are float64, as in grown, so that no number of lines
/// overflows; they are exact up to 2^53 EMU, far past the frame's range.
pub(crate) fn shrunk(b: &TableBranch, l: Line, lo: i64, hi: i64) -> f64 {
    todo!()
}
