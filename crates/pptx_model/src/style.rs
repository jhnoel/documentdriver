use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Object {
    /// merge copies a derive read's notes onto the object, in order.
    pub(crate) fn merge(&self, n: &pptx_derive::Notes) {
        todo!()
    }
}

impl Reader {
    /// color resolves a colour element (derive.ColorCtx.ShowColor, the read
    /// half the property codecs share). Failures are recorded against prop.
    pub(crate) fn color(&self, o: &Object, prop: &str, el: impl Into<Option<Node>>, ph_clr: Option<&pptx_derive::Color>) -> Option<Rc<pptx_derive::ShownColor>> {
        todo!()
    }

    /// fill resolves an object's fill (derive.ColorCtx.ReadFill, shared with
    /// the fill codec). chain holds spPr elements.
    pub(crate) fn fill(&self, o: &Object, chain: &[Link], style: impl Into<Option<Node>>, gfill: Option<&pptx_derive::Fill>, group: bool) -> Option<Rc<pptx_derive::Fill>> {
        todo!()
    }

    /// line resolves each outline property separately (derive.ColorCtx.ReadLine,
    /// shared with the line codecs).
    pub(crate) fn line(&self, o: &Object, chain: &[Link], style: impl Into<Option<Node>>) -> Option<Rc<pptx_derive::Line>> {
        todo!()
    }
}

/// links maps the reader chain to derive links.
pub(crate) fn links(chain: &[Link]) -> Vec<pptx_derive::Link> {
    todo!()
}

/// ColorString is a compact form of a colour shared by both views and the
/// full-detail properties: "#RRGGBB" for sRGB, else the reference and its
/// modifiers followed by the displayed hex, as in "accent1 lumMod=75000
/// #2F5597" or "sys:windowText #000000". An unresolved hex is "#?".
pub fn color_string(c: Option<&pptx_derive::ShownColor>) -> String {
    todo!()
}
