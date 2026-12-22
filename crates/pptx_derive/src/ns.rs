use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DML is DrawingML main.
pub static DML: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/drawingml/2006/main",
    "http://purl.oclc.org/ooxml/drawingml/main",
];

/// PML is PresentationML main.
pub static PML: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/presentationml/2006/main",
    "http://purl.oclc.org/ooxml/presentationml/main",
];

/// REL is the relationships namespace used for r:id attributes.
pub static REL: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "http://purl.oclc.org/ooxml/officeDocument/relationships",
];

/// MC is markup compatibility.
pub static MC: &'static [&'static str] = &["http://schemas.openxmlformats.org/markup-compatibility/2006"];

/// P14 is the PowerPoint 2010 extension namespace (sections:
/// p14:sectionLst), which Strict files share.
pub static P14: &'static [&'static str] = &["http://schemas.microsoft.com/office/powerpoint/2010/main"];

/// P15 is the PowerPoint 2013 extension namespace (comment replies:
/// p15:parentCm).
pub static P15: &'static [&'static str] = &["http://schemas.microsoft.com/office/powerpoint/2012/main"];

/// A14 is the Office 2010 drawing namespace (a14:m, an equation in a
/// paragraph).
pub static A14: &'static [&'static str] = &["http://schemas.microsoft.com/office/drawing/2010/main"];

/// A16 is the Office 2014 drawing namespace (a16:creationId).
pub static A16: &'static [&'static str] = &["http://schemas.microsoft.com/office/drawing/2014/main"];

/// Is reports whether n is an element with local name local in one of the
/// namespaces in fam.
pub fn is(n: impl Into<Option<Node>>, fam: &[String], local: &str) -> bool {
    todo!()
}

/// In reports whether n is an element in one of the namespaces in fam.
pub fn in_(n: impl Into<Option<Node>>, fam: &[String]) -> bool {
    todo!()
}

/// Child returns the first element child of n with local name local in fam.
pub fn child(n: impl Into<Option<Node>>, fam: &[String], local: &str) -> Option<Node> {
    todo!()
}

/// Path follows a chain of children in fam, returning nil if any is missing.
pub fn path(n: impl Into<Option<Node>>, fam: &[String], locals: &[&str]) -> Option<Node> {
    todo!()
}

/// AttrNS returns the value of an attribute in one of the namespaces of
/// fam with local name local.
pub fn attr_ns(n: Node, fam: &[String], local: &str) -> Option<String> {
    todo!()
}
