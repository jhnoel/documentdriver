use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// picturePixelPt is the size of one image pixel in points: 96 pixels
/// per inch (docs/contract.md §3, Pictures).
pub(crate) const PICTURE_PIXEL_PT: f64 = 0.75;

impl ObjectAddSpec {
    /// runPicture adds a picture (object.add kind picture): a rect placed
    /// as box or pin gives (pin alone: the image's pixel size at 96 pixels
    /// per inch) is made a Foreign shape with the Img cells of its crop and
    /// a ForeignData that relates to its media part.
    pub(crate) fn run_picture(&self, ws: &vsdx_edit::Workspace, aliases: &std::collections::BTreeMap<String, String>, units: &str, id_src: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// makePicture turns the new rect at addr into a picture of in with
/// crop.
pub(crate) fn make_picture(ws: &vsdx_edit::Workspace, addr: &str, in_: &ImageInput, crop: &[f64]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// pictureNode is a picture shape in the working tree: its page part,
/// node and the ForeignData element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct PictureNode {
    pub(crate) part: String,
    pub(crate) node: Option<Node>,
    pub(crate) foreign: Option<Node>,
    pub(crate) root: Option<Node>,
}

/// loadPicture finds the picture at addr for image and crop, refusing
/// (operation_failed at field) a shape that is not a picture and a
/// picture a master instance inherits.
pub(crate) fn load_picture(ws: &vsdx_edit::Workspace, addr: &str, field: &str) -> std::result::Result<PictureNode, gostd::Error> {
    todo!()
}

/// setPicture applies object.set image and crop: a new image relates
/// the picture to its media part (reused by hash), keeping every cell,
/// and releases the old one; a crop writes the Img cells. A value equal
/// to what read shows writes nothing.
pub(crate) fn set_picture(ws: &vsdx_edit::Workspace, s: &ObjectSetSpec, aliases: &std::collections::BTreeMap<String, String>) -> std::result::Result<(Vec<String>, String), gostd::Error> {
    todo!()
}

/// loadCellsOnly returns the picture's Width and Height in inches as
/// stored on its node.
pub(crate) fn load_cells_only(_arg0: &vsdx_edit::Workspace, _arg1: &vsdx_vsd::Address, _arg2: &str, pn: &PictureNode) -> std::result::Result<[f64; 2], gostd::Error> {
    todo!()
}

/// cellOf returns the direct Cell child of n named name.
pub(crate) fn cell_of(n: Node, name: &str) -> Option<Node> {
    todo!()
}

/// attrOf returns attribute name of n, "" when absent.
pub(crate) fn attr_of(n: Node, name: &str) -> String {
    todo!()
}

pub(crate) type IdSource = Rc<dyn ids::Source>;

/// picturePage returns the page part and working root of a's page.
pub(crate) fn picture_page(ws: &vsdx_edit::Workspace, a: &vsdx_vsd::Address) -> std::result::Result<PictureNode, gostd::Error> {
    todo!()
}

/// cellsXML writes cells as Cell elements with single-quoted attributes.
pub(crate) fn cells_xml(cells: &[vsdx_edit::EditCell]) -> Vec<u8> {
    todo!()
}
