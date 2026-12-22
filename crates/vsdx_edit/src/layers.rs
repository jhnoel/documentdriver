use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// LayerEdit is one change to a page's Layer section: the row with
/// index IX gets Cells set (an existing row), is removed (Remove), or is
/// added (New, Cells then being the whole row in vsd.LayerCells order).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerEdit {
    pub ix: i64,
    pub cells: Vec<EditCell>,
    pub new: bool,
    pub remove: bool,
}

impl Workspace {
    /// SetLayers applies edits, in order, to the Layer section of the page
    /// sheet of page (page0) in pages.xml: an existing row (matched by its
    /// IX) has its cells set (setRowCell: a cell it lacks is added at the
    /// end of the row), or is removed; a new row is appended to the
    /// section, which is created at the end of the page sheet's sections
    /// when the page has none. A section left without rows is removed. It
    /// checks nothing about membership or numbering: the caller refuses a
    /// removal shapes depend on. A missing page or row is an ErrNotFound
    /// error, a page without a page sheet an ErrNoPageSheet one.
    pub fn set_layers(&self, page: &str, edits: &[LayerEdit]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// layerTarget returns the pages part, a handle declaring the page
    /// sheet of page (page0) as the write's target, and the page sheet.
    pub(crate) fn layer_target(&self, page: &str) -> std::result::Result<(String, Rc<ooxml_edit::Handle>, Node), gostd::Error> {
        todo!()
    }

    /// RenumberLayers gives the Layer rows of the page sheet of page
    /// (page0) new indices: a row whose IX is a key of to gets the value
    /// as its IX, and the rows are then put in the order of their indices,
    /// moving only from the first row out of place (a nil to only puts
    /// them in order). Rows keep their cells and bytes; the caller
    /// rewrites the memberships that name them and refuses what it cannot
    /// rewrite. A page with no Layer section, or a row of the section with
    /// an IX that is not a number, is an ErrNotFound error.
    pub fn renumber_layers(&self, page: &str, to: &std::collections::BTreeMap<i64, i64>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// layerRow returns the Row child of the Layer section sec whose IX is
/// ix, or nil (also when sec is nil).
pub(crate) fn layer_row(sec: impl Into<Option<Node>>, ix: i64) -> Option<Node> {
    todo!()
}

/// layerRowFragment returns a Layer Row of index ix holding cells, as
/// XML.
pub(crate) fn layer_row_fragment(ix: i64, cells: &[EditCell]) -> Vec<u8> {
    todo!()
}

impl Workspace {
    /// appendRow parses frag, one Row element, under the section sec of
    /// part and inserts it at the end of the section's rows.
    pub(crate) fn append_row(&self, part: &str, sec: Node, frag: &[u8]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// ensureSectionIn returns the Section named name of the sheet element
    /// el (schema type typ, v:PageSheet), creating an empty one at the end
    /// of el's sections when it has none.
    pub(crate) fn ensure_section_in(&self, part: &str, el: Node, typ: &str, name: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}
