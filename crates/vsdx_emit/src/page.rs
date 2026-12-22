use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Page is a new page: stored ID, name, size in inches and print
/// orientation (1 portrait, 2 landscape; 0 writes none), and the
/// relationship id of its part in pages.xml.rels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub id: u32,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub orientation: i64,
    pub rel_id: String,
}

/// PageXML returns the Page element of pages.xml: ID, NameU and Name,
/// ViewScale -1, ViewCenterX/Y at the page centre, a PageSheet
/// (LineStyle, FillStyle, TextStyle 0) with PageWidth, PageHeight,
/// PageScale and DrawingScale 1 (U IN), DrawingSizeType 1,
/// DrawingScaleType 0 and, when Orientation is set,
/// PrintPageOrientation; then Rel r:id. Chunk K6.
pub fn page_xml(p: &Page) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// pageCell returns one PageSheet Cell element: Name n with value v,
/// carrying U='IN' when unit is "IN".
pub(crate) fn page_cell(n: &str, v: &str, unit: &str) -> String {
    todo!()
}

/// PageContentsXML returns an empty page part: PageContents in the main
/// namespace with xml:space="preserve" and an empty Shapes element, as
/// the corpus's pages hold. Chunk K6.
pub fn page_contents_xml() -> Vec<u8> {
    todo!()
}
