use ooxml_tree::{Kind, Node};

/// DML is DrawingML main.
pub static DML: &[&str] = &[
    "http://schemas.openxmlformats.org/drawingml/2006/main",
    "http://purl.oclc.org/ooxml/drawingml/main",
];

/// PML is PresentationML main.
pub static PML: &[&str] = &[
    "http://schemas.openxmlformats.org/presentationml/2006/main",
    "http://purl.oclc.org/ooxml/presentationml/main",
];

/// REL is the relationships namespace used for r:id attributes.
pub static REL: &[&str] = &[
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "http://purl.oclc.org/ooxml/officeDocument/relationships",
];

/// MC is markup compatibility.
pub static MC: &[&str] = &["http://schemas.openxmlformats.org/markup-compatibility/2006"];

/// P14 is the PowerPoint 2010 extension namespace (sections:
/// p14:sectionLst), which Strict files share.
pub static P14: &[&str] = &["http://schemas.microsoft.com/office/powerpoint/2010/main"];

/// P15 is the PowerPoint 2013 extension namespace (comment replies:
/// p15:parentCm).
pub static P15: &[&str] = &["http://schemas.microsoft.com/office/powerpoint/2012/main"];

/// A14 is the Office 2010 drawing namespace (a14:m, an equation in a
/// paragraph).
pub static A14: &[&str] = &["http://schemas.microsoft.com/office/drawing/2010/main"];

/// A16 is the Office 2014 drawing namespace (a16:creationId).
pub static A16: &[&str] = &["http://schemas.microsoft.com/office/drawing/2014/main"];

/// Is reports whether n is an element with local name local in one of the
/// namespaces in fam.
pub fn is(n: impl Into<Option<Node>>, fam: &[&str], local: &str) -> bool {
    let Some(n) = n.into() else { return false };
    n.kind() == Kind::ElementNode && n.local_is(local) && fam.contains(&n.space())
}

/// In reports whether n is an element in one of the namespaces in fam.
pub fn in_(n: impl Into<Option<Node>>, fam: &[&str]) -> bool {
    let Some(n) = n.into() else { return false };
    n.kind() == Kind::ElementNode && fam.contains(&n.space())
}

/// Child returns the first element child of n with local name local in fam.
pub fn child(n: impl Into<Option<Node>>, fam: &[&str], local: &str) -> Option<Node> {
    n.into()?.children_seq().find(|&c| is(c, fam, local))
}

/// Path follows a chain of children in fam, returning nil if any is missing.
pub fn path(n: impl Into<Option<Node>>, fam: &[&str], locals: &[&str]) -> Option<Node> {
    let mut n = n.into();
    for l in locals {
        n = child(n, fam, l);
        n?;
    }
    n
}

/// AttrNS returns the value of an attribute in one of the namespaces of
/// fam with local name local.
pub fn attr_ns(n: Node, fam: &[&str], local: &str) -> Option<String> {
    fam.iter()
        .find_map(|u| n.attr_ns(u, local))
        .map(|v| v.into_owned())
}

/// attr_or_empty returns an attribute's value, "" when it is not written.
pub(crate) fn attr_or_empty(n: Node, qname: &str) -> String {
    n.attr(qname).map(|v| v.into_owned()).unwrap_or_default()
}
