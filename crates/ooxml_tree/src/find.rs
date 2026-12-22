use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Node {
    /// Walk calls fn for n and each of its descendants in document order. If fn
    /// returns false, the node's descendants are skipped. It keeps its own
    /// stack, so a tree of any depth walks without recursion.
    pub fn walk(self, fn_: &mut dyn FnMut(Node) -> bool) {
        todo!()
    }

    /// FindAll returns the descendant elements of n (excluding n) with namespace
    /// URI uri and local name local, in document order.
    pub fn find_all(self, uri: &str, local: &str) -> Vec<Node> {
        todo!()
    }

    /// Find returns the first descendant element of n with namespace URI uri and
    /// local name local, or nil.
    pub fn find(self, uri: &str, local: &str) -> Option<Node> {
        todo!()
    }

    /// FindQName returns the descendant elements of n whose qualified name is
    /// exactly qname as written, in document order.
    pub fn find_q_name(self, qname: &str) -> Vec<Node> {
        todo!()
    }

    /// Child returns the first element child of n with namespace URI uri and
    /// local name local, or nil.
    pub fn child(self, uri: &str, local: &str) -> Option<Node> {
        todo!()
    }
}

/// step is one step of a selector.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Step {
    /// preceded by "//"
    pub(crate) deep: bool,
    /// qualified name or "*"
    pub(crate) name: String,
    /// 1-based position among matches, 0 for all
    pub(crate) index: i64,
    /// [@attr='value'] predicate; value may be empty
    pub(crate) attr: String,
    pub(crate) value: String,
    pub(crate) has_attr: bool,
}

impl Document {
    /// Select evaluates a small XPath-like selector against the document:
    ///
    ///     /p:sld/p:cSld/p:spTree/p:sp[2]
    ///     //p:cNvPr[@id='4']
    ///     //a:off[1]
    ///
    /// Steps are separated by "/" (child) or "//" (descendant). A step is a
    /// qualified name or "*", optionally followed by [n] (1-based position among
    /// the step's matches under one context node) and/or [@attr='value'] or
    /// [@attr]. Prefixes are resolved through the declarations in scope at the
    /// document element and compared by namespace URI; a prefix the document
    /// element does not declare is compared literally.
    pub fn select(self, sel: &str) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }
}

impl Step {
    /// matches reports whether element e satisfies the selector step s.
    pub(crate) fn matches(&self, root: impl Into<Option<Node>>, e: Node) -> bool {
        todo!()
    }
}

/// parseSelector parses selector sel into steps, returning an error for malformed selectors.
pub(crate) fn parse_selector(sel: &str) -> std::result::Result<Vec<Step>, gostd::Error> {
    todo!()
}
