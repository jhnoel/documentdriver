use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// smallTree returns the tree of a small part of the working copy (the
    /// workbook, styles, a table). It refuses the parts the streaming rule
    /// keeps out of trees: worksheets and the shared strings.
    pub(crate) fn small_tree_(&self, part: &str) -> std::result::Result<Option<Document>, gostd::Error> {
        todo!()
    }
}

/// defaultStylesRoot returns the styleSheet root of DefaultStyles in
/// namespace ns, parsed on its own: the lists a workbook without a styles
/// part plans against before the part is added (Workspace.Styles).
pub(crate) fn default_styles_root(ns: &str) -> std::result::Result<Option<Node>, gostd::Error> {
    todo!()
}

/// mainPartError is the error for the workbook part called name ("" when
/// no relationship names one) that cannot be found or read, because of
/// cause: opc's one wording (rule R7).
pub(crate) fn main_part_error(name: &str, cause: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Workspace {
    /// readBook reads the workbook tree: its sheets in tab order (with their
    /// relationship's part and kind), workbookPr@date1904 and
    /// calcPr@fullCalcOnLoad. A sheet whose relationship or part is missing
    /// is listed with Part "" (an op on it is unreadable_target).
    pub(crate) fn read_book(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// TableRef is one table (a ListObject) as its part stores it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableRef {
    /// Name is table@displayName (the name formulas and `table:` use);
    /// Part the table part; Sheet the name of the sheet it is on.
    pub name: String,
    pub part: String,
    pub sheet: String,
    /// Ref is table@ref, normalised (header and totals rows included).
    pub ref_: xlsx_formula::Range,
    /// HeaderRows is headerRowCount (default 1); TotalsRows totalsRowCount
    /// (default 0).
    pub header_rows: i64,
    pub totals_rows: i64,
    /// Columns are the tableColumn names, in order.
    pub columns: Vec<String>,
}

impl Workspace {
    /// Tables returns the tables of sheet (by name, ignoring case), in the
    /// order of the sheet's relationships. A table part that cannot be read
    /// is left out: an op that needs it refuses on its own target.
    pub fn tables(&self, sheet_name: &str) -> std::result::Result<Vec<TableRef>, gostd::Error> {
        todo!()
    }

    /// WorkbookTree returns the workbook part's tree for reading. Changes go
    /// through WorkbookHandle, which declares them.
    pub fn workbook_tree(&self) -> std::result::Result<Option<Document>, gostd::Error> {
        todo!()
    }

    /// SmallTree returns the tree of a small part (styles, a table, a
    /// drawing) for reading; a worksheet or the shared strings is refused.
    /// Changes go through the edit core (Core().Part), which declares them.
    pub fn small_tree(&self, part: &str) -> std::result::Result<Option<Document>, gostd::Error> {
        todo!()
    }

    /// insertSmall inserts frag, one element named local and its content,
    /// all written unprefixed (the main namespace is bound as the default
    /// while it parses), as the last member of its slot in container c
    /// (complex type typ) of small part part: the edit core's Parse, SlotEnd
    /// and Insert, so the element lands where the schema orders it, in the
    /// part's own main namespace (Transitional or Strict).
    pub(crate) fn insert_small(&self, part: &str, c: Node, typ: &str, local: &str, frag: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// insertSmallEach is insertSmall for several fragments, inserted in
    /// order as the last members of their slot: the slot's end is found
    /// once, so the cost is linear in the container and the fragments.
    pub(crate) fn insert_small_each(&self, part: &str, c: Node, typ: &str, local: &str, frags: &[String]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
