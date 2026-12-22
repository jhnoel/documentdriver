use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrSharedID reports a shape of a copy whose stored ID another shape
    /// of the page also has: Sheet.N! references and Connect rows naming
    /// that ID are ambiguous, so the copy's could not be renumbered
    /// faithfully.
    pub fn err_shared_id = "vsdx edit: another shape on the page has the same ID"
}

gostd::sentinel! {
    /// ErrForeignRef reports a formula in a copy that names another sheet
    /// in a form other than Sheet.N!, ThePage! or TheDoc! (a shape by its
    /// name): it cannot be followed to a shape ID.
    pub fn err_foreign_ref = "vsdx edit: a formula names another shape by its name"
}

gostd::sentinel! {
    /// ErrOutsideGlue reports glue from a copied shape to a shape outside
    /// the copy by a cell other than a connector's begin or end (a control
    /// handle glued to a shape): the copy could not drop it the way
    /// object.delete frees a connector end.
    pub fn err_outside_glue = "vsdx edit: glued to a shape outside the copy by a cell other than a connector end"
}

impl Workspace {
    /// DuplicateShape copies the shape at shape, with every shape nested in
    /// it, onto the same page, just after the original in its container (in
    /// front of it in paint order, as pptx's object.duplicate places the
    /// copy), and returns the copies' addresses in document order (the
    /// copy of shape first). Every copied shape gets a new ID, the next
    /// free IDs of the page in document order, and a copied UniqueID gets
    /// guid(); every other attribute, cell, section and text is copied
    /// byte for byte (Master and MasterShape, styles, shape data,
    /// geometry, a picture's relationship id, so pictures share their
    /// media). Inside the copy, the Sheet.N! references of every formula
    /// whose N is a copied shape name its copy (formula.RenumberSheets);
    /// references to shapes outside the copy are kept. Connect rows
    /// between two copied shapes are copied with both ends renumbered;
    /// glue from a copied connector end to a shape outside the copy (or to
    /// a missing shape) is not copied, and that end of the copy is freed as
    /// object.delete frees a survivor's end: its glue formulas go and its
    /// values stay. Rows glued to the original from outside are not
    /// copied. Refused, changing nothing: a copied ID another shape of the
    /// page shares (ErrSharedID), a formula naming a shape by name
    /// (ErrForeignRef), outside glue from a cell other than an end
    /// (ErrOutsideGlue). A missing shape is ErrNotFound.
    pub fn duplicate_shape(&self, shape: &str, guid: &mut dyn FnMut() -> String) -> std::result::Result<Vec<String>, gostd::Error> {
        todo!()
    }
}

/// shapesOf returns the Shape elements of the subtree at n (n first),
/// in document order, leaving out deleted shapes (vsd.Deleted) and
/// their subtrees: a copy keeps those as they are.
pub(crate) fn shapes_of(n: Node) -> Vec<Node> {
    todo!()
}

/// duplicateConnects sorts the page's Connect rows for a copy whose
/// shapes' old IDs map to new ones by ids (copyOf the copied Shape of
/// each old ID): inner are the rows whose FromSheet and ToSheet are
/// both copied, to be copied renumbered; frees the copied connector
/// ends glued outside the copy (or to a missing shape), to be freed,
/// and outside the IDs those ends were glued to. A row from a copied
/// shape to outside the copy by a cell other than BeginX or EndX is
/// ErrOutsideGlue. Rows from outside the copy are not the copy's.
pub(crate) fn duplicate_connects(root: Node, ids: &std::collections::BTreeMap<u32, u32>, copy_of: &std::collections::BTreeMap<u32, Node>) -> std::result::Result<(Vec<Node>, Vec<FreeEnd>, std::collections::BTreeMap<u32, bool>), gostd::Error> {
    todo!()
}

impl Workspace {
    /// insertConnectCopies appends a copy of each Connect row of rows to
    /// its own Connects element (the end of its Connect slot, each after
    /// the previous copy), with FromSheet and ToSheet renumbered by ids.
    pub(crate) fn insert_connect_copies(&self, part: &str, rows: &[Node], ids: &std::collections::BTreeMap<u32, u32>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
