use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RawCell is one <c> of sheetData as stored, before interpretation: no
/// shared string is resolved, no style is applied, no number is parsed,
/// no _xHHHH_ escape is decoded and no formula is translated.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RawCell {
    /// Row and Col are the cell's 1-based position: from its r attribute,
    /// or, when r is absent, the row's number and the column after the
    /// previous cell's (column 1 for the first).
    pub row: i64,
    pub col: i64,
    /// T is the t attribute as stored ("s", "str", "inlineStr", "b", "e",
    /// "n", "d"); "" when absent, which means "n".
    pub t: String,
    /// S is the s attribute (the cellXfs index); 0 when absent, Excel's
    /// default. SOK is false when s is present but not a non-negative
    /// integer (the reader then treats the style as unknown).
    pub s: i64,
    pub sok: bool,
    /// CM and VM are the cm and vm attributes (1-based indexes into the
    /// metadata part's cellMetadata and valueMetadata); 0 when absent or
    /// not a positive integer.
    pub cm: i64,
    pub vm: i64,
    /// V is the character data of <v>, entity-decoded; HasV says <v> was
    /// present (an empty <v/> is HasV with V "").
    pub v: String,
    pub has_v: bool,
    /// IS is the plain text of an inline string <is>: the <t> of <is> and
    /// of each <r> run, joined, phonetic runs (<rPh>) left out; HasIS says
    /// <is> was present.
    pub is: String,
    pub has_is: bool,
    /// F is the cell's <f>, if any.
    pub f: Formula,
    /// Master is, for a shared formula (F.Type Shared with a valid si), the
    /// 1-based index in Index.Masters of the master in effect at this cell:
    /// the cell itself for a master, else the latest master of its si
    /// before it in document order. 0 when there is none (an orphan child,
    /// or not a shared formula). Resolved when the cell is read, so an si
    /// reused within one row resolves each child to the master before it.
    pub master: i64,
    /// In is the 1-based index, in Index.Anchors, of the array formula or
    /// data table whose ref holds this cell when this cell is not that
    /// formula's anchor; 0 when it is in none. A cell that has its own <f>
    /// is never In an anchor (its own formula wins; the file is malformed
    /// and the reader shows what the cell stores).
    pub in_: i64,
}

impl RawCell {
    /// Empty reports whether the cell holds no content: no value, no inline
    /// string and no formula (a style-only cell). The used range and --limit
    /// count only cells that are not Empty (survey R13).
    pub fn empty(&self) -> bool {
        todo!()
    }
}

/// FormulaType is the t attribute of <f>.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum FormulaType {
    #[default]
    Normal = 0,
    Shared = 1,
    Array = 2,
    DataTable = 3,
    UnknownType = 4,
}

/// Formula is a cell's <f> as stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Formula {
    /// Present says the cell has an <f> element.
    pub present: bool,
    pub type_: FormulaType,
    /// Text is the entity-decoded character data of <f>: the stored form
    /// (no "=", _xlfn. prefixes written out). "" for a shared child.
    pub text: String,
    /// Ref is the ref attribute as stored ("" when absent): the cells of a
    /// shared group, an array or a data table.
    pub ref_: String,
    /// SI is the si attribute of a shared formula; SIOK is false when it
    /// is absent or not a non-negative integer.
    pub si: i64,
    pub siok: bool,
    /// DataTable attributes as stored (ECMA-376 Part 1 §18.3.1.40), for
    /// the data-table note: dt2D, dtr, r1 and r2.
    pub dt2_d: bool,
    pub dtr: bool,
    pub r1: String,
    pub r2: String,
}

/// Row is one <row> as Scan hands it to the caller.
#[derive(Clone, Default)]
pub struct Row {
    /// Num is the 1-based row number: the r attribute, or the previous
    /// row's number plus one when r is absent.
    pub num: i64,
    /// Hidden is row@hidden ("1" or "true"). A zero-height row (ht="0")
    /// without hidden is not hidden (brief: say so in help).
    pub hidden: bool,
    /// Styled is a row with a format of its own (customFormat true and s
    /// other than 0), which Excel gives the row's cells the file does not
    /// store.
    pub styled: bool,
    /// Cells are the row's cells inside the band's columns, in column
    /// order. The slice and the RawCells are reused for the next row:
    /// the caller copies what it keeps (the strings themselves stay
    /// valid).
    pub cells: Vec<RawCell>,
    /// Index is the Index being built: during the callback, Master and
    /// Anchors answer for everything read so far (which includes every
    /// master and anchor a cell of this row can refer to).
    pub index: Option<Rc<Index>>,
}
