use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// fillObject derives one object's values: geometry (box, ends, sites,
/// the geom form and path),
/// paint (fill, line), text (html, plain text), the text block,
/// shape data and hyperlinks, each
/// omitted with a reason when it cannot be derived. form is scratch for
/// the text formats, reused across a page's shapes (nil for a fresh one).
pub(crate) fn fill_object(o: Option<&Object>, r: Option<&Rc<vsdx_inherit::Resolver>>, s: Option<&Rc<vsdx_inherit::Shape>>, f: vsdx_place::Frame, page_h: f64, opt: &Options, form: Option<&mut vsdx_text::Formats>) {
    todo!()
}
