use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SupportedNamespaces are the namespaces whose mc:Choice branches are
/// projected: the set taken to be understood by PowerPoint 2016 (16.0) as
/// shipped. It is a decision recorded in docs/design.md, not a verified
/// fact: PowerPoint is not available to test it. Namespaces introduced
/// after 2016 (for example 3D models, 2017) are not listed, so their
/// Fallback is projected.
pub static SUPPORTED_NAMESPACES: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("http://schemas.microsoft.com/office/drawing/2007/8/2/chart", "c14"),
    ("http://schemas.microsoft.com/office/drawing/2010/main", "a14"),
    ("http://schemas.microsoft.com/office/drawing/2012/main", "a15"),
    ("http://schemas.microsoft.com/office/drawing/2014/chartex", "cx"),
    ("http://schemas.microsoft.com/office/drawing/2014/main", "a16"),
    ("http://schemas.microsoft.com/office/drawing/2015/9/8/chartex", "cx1"),
    ("http://schemas.microsoft.com/office/powerpoint/2010/main", "p14"),
    ("http://schemas.microsoft.com/office/powerpoint/2012/main", "p15"),
    ("urn:schemas-microsoft-com:vml", "v"),
]));

/// Branch is the projected branch of an mc:AlternateContent element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Branch {
    /// Node is the chosen mc:Choice or mc:Fallback, nil if neither applies.
    pub node: Option<Node>,
    /// Fallback is true when the Fallback was chosen.
    pub fallback: bool,
    /// Requires is the chosen Choice's Requires attribute.
    pub requires: String,
    /// Unsupported lists the namespaces of skipped Choices.
    pub unsupported: Vec<String>,
}

/// SelectBranch picks the branch of mc:AlternateContent ac that a consumer
/// supporting SupportedNamespaces reads: the first Choice all of whose
/// Requires prefixes resolve to supported namespaces, else the Fallback.
pub fn select_branch(ac: Node) -> Branch {
    todo!()
}
