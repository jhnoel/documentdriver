use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// AttrDel is the attribute that marks a ShapeSheet element (a shape,
/// a section, a row) deleted locally.
pub const ATTR_DEL: &str = "Del";

/// Deleted reports whether element n is deleted locally: its Del
/// attribute holds a true boolean (MS-VSDX Shape_Type and the Visio
/// XML reference: "A flag indicating whether the element is deleted
/// locally."). Visio writes a deleted Shape inside a master instance
/// for a master sub-shape the instance deleted, with MasterShape naming
/// the master's shape and the ID 4294967295 (corpus 60973.vsdx). Such a
/// shape, and anything under it, is not an object: it is never read,
/// found, drawn, addressed or written, and its ID is not one the page
/// allocates from.
pub fn deleted(n: Node) -> bool {
    todo!()
}
