use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// mcURI is the markup-compatibility namespace of mc:Ignorable (ECMA-376
/// Part 3), shared by every OOXML vocabulary.
pub(crate) const MC_URI: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

impl Verifier {
    /// skipAttr marks attribute qname at offset at as excluded from byte comparisons.
    pub(crate) fn skip_attr(&mut self, at: i64, qname: &str) {
        todo!()
    }

    /// startTag returns n's start tag in doc, without the attributes the plan
    /// declared may change on it.
    pub(crate) fn start_tag(&self, n: Node, doc: Document) -> Vec<u8> {
        todo!()
    }
}

/// ignorable returns the qualified name and the tokens of root's
/// mc:Ignorable attribute, or "" when it has none.
pub(crate) fn ignorable(root: Node) -> (String, Vec<String>) {
    todo!()
}

impl Verifier {
    /// checkRoot holds the root element's declared namespace changes to what
    /// was declared: the declarations and the mc:Ignorable attribute are left
    /// out of the byte comparison (skip) and checked here instead.
    pub(crate) fn check_root(&mut self, orig: impl Into<Option<Node>>, cur: Node, decls: &std::collections::BTreeMap<String, RootNamespace>) {
        todo!()
    }
}
