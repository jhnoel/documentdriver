use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// hyperlinksOf sets o's effective Hyperlink rows (inherit.Hyperlinks)
/// and their origin: local when the shape stores one of the rows,
/// master when every row comes from its master. A boolean cell whose
/// stored value is not a boolean is left out of its entry with an
/// omission naming hyperlinks[i] and the cell.
pub(crate) fn hyperlinks_of(o: &Object, r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>) {
    todo!()
}
