use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Hyperlink is one <hyperlink> of a worksheet's <hyperlinks> element,
/// its attributes decoded (CT_Hyperlink: ref, r:id, location, tooltip,
/// display; nothing else is defined).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hyperlink {
    /// Ref is hyperlink@ref as stored; Area is it parsed
    /// (formula.ParseArea, normalised) and AreaOK whether it parsed.
    pub ref_: String,
    pub area: xlsx_formula::Range,
    pub area_ok: bool,
    /// RID is the r:id attribute (the relationships namespace of either
    /// flavour, found by namespace, not by prefix); "" when absent.
    pub rid: String,
    /// Location, Display and Tooltip are the attributes, "" when absent.
    pub location: String,
    pub display: String,
    pub tooltip: String,
    /// Start and End are the element's byte span in the xml Hyperlinks
    /// read (0 in an Index).
    pub start: i64,
    pub end: i64,
}

/// hyperlinkOf reads the attributes of a <hyperlink> start tag n, its
/// namespace scope pushed on ns.
pub(crate) fn hyperlink_of(ns: &ooxml_tree::NSStack, n: Node) -> Hyperlink {
    todo!()
}

impl Index {
    /// Hyperlinks returns the worksheet's hyperlinks in document order
    /// (hyperlinks/hyperlink in either main namespace; other children are
    /// skipped).
    pub fn hyperlinks(&self) -> Vec<Hyperlink> {
        todo!()
    }
}

/// HyperlinkList is a <hyperlinks> element read by ReadHyperlinks: where
/// its content ends (the start of its end tag; the end of the element for
/// a self-closing one, which then has no content) and its hyperlinks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HyperlinkList {
    pub content_end: i64,
    /// Empty is true for a self-closing <hyperlinks/>.
    pub empty: bool,
    pub links: Vec<Hyperlink>,
}

/// ReadHyperlinks reads xml, one <hyperlinks> element of a worksheet as
/// edit.Sheet.Element gives it, in the scope of decls (the worksheet
/// root's namespace declarations as written, " xmlns=... xmlns:r=..."),
/// so that an r:id whose prefix the root declares resolves. Spans are
/// offsets into xml. Errors: xml that is not one well-formed element, a
/// root other than hyperlinks, or a child of it other than hyperlink.
pub fn read_hyperlinks(xml: &str, decls: &str) -> std::result::Result<HyperlinkList, gostd::Error> {
    todo!()
}

/// linkVisitor is ReadHyperlinks' scan: the wrapper at depth 1, the
/// hyperlinks element at depth 2, its hyperlink children at depth 3.
#[derive(Clone, Debug, Default)]
pub(crate) struct LinkVisitor {
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) depth: i64,
    pub(crate) base: i64,
    pub(crate) roots: i64,
    pub(crate) cur: Hyperlink,
    pub(crate) list: HyperlinkList,
    pub(crate) err: Option<gostd::Error>,
}

impl ooxml_tree::Visitor for LinkVisitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl LinkVisitor {
    /// Start records the hyperlinks root and reads each hyperlink's
    /// attributes.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End records a hyperlink's span and the root's content end.
    pub fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf ignores text and comments: only elements matter.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
