use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// StyleRegion is one entry of read --detail styles: a rectangle of
/// stored cells that share one format, and that format in range.format's
/// fields (a plan that sends it back as range.format changes nothing).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct StyleRegion {
    #[tag(json = "at")]
    pub at: String,
    #[tag(embed)]
    pub format: xlsx_cellfmt::Format,
}

/// styler builds the style regions of a read, one row at a time: each
/// row's stored cells with a format other than the default become runs
/// of adjacent cells with the same format, and a run extends the
/// rectangle above it when that rectangle spans the same columns with
/// the same format and ended on the row before. Memory is the open
/// rectangles of one row plus the regions found.
#[derive(Clone)]
pub(crate) struct Styler {
    pub(crate) b: Rc<Book>,
    pub(crate) styles: Option<Rc<Styles>>,
    pub(crate) sheet: String,
    pub(crate) open: RefCell<Vec<Rect>>,
    pub(crate) done: RefCell<Vec<Rect>>,
    pub(crate) runs: RefCell<Vec<Rect>>,
    /// rowStyled says a read row has a format of its own.
    pub(crate) row_styled: Cell<bool>,
}

/// rect is a rectangle of cells r1..r2 by c1..c2 with one format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Rect {
    pub(crate) r1: i64,
    pub(crate) c1: i64,
    pub(crate) r2: i64,
    pub(crate) c2: i64,
    pub(crate) key: String,
    pub(crate) format: xlsx_cellfmt::Format,
}

/// newStyler returns the styler of a read of sheet name.
pub(crate) fn new_styler(b: &Rc<Book>, name: &str) -> Rc<Styler> {
    todo!()
}

impl Styler {
    /// row adds a scanned row's stored cells.
    pub(crate) fn row(&self, sr: &xlsx_sheet::Row) {
        todo!()
    }

    /// finish returns the regions in the order of their top-left cells,
    /// clipped to the rows before cut (cut 0: none; a read the unit lists cut
    /// earlier than the scan), and notes row and column formats the regions
    /// cannot show: Excel gives them to the cells the file does not store.
    pub(crate) fn finish(&self, ix: Option<&xlsx_sheet::Index>, c1: i64, c2: i64, cut: i64) -> Vec<StyleRegion> {
        todo!()
    }
}
