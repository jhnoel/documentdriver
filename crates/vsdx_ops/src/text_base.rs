use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// textBase returns the emit.Base of sh: the stored value each of its
/// Character and Paragraph rows takes from below the shape (its master
/// shape's row of the same IX, else the style chain), the value read
/// compares a row's own cells against. A style sheet stores only row 0
/// of each section, and Visio formats a row past it with the text
/// style's values, so a row above 0 that nothing below stores takes
/// the style chain's row 0: the shape's text style, else its master
/// shape's (inherit.Resolver.StyleBase and StyleCell), the chain Cell
/// walks after the master.
pub(crate) fn text_base(r: &vsdx_inherit::Resolver, sh: Option<&vsdx_inherit::Shape>) -> vsdx_emit::Base {
    todo!()
}
