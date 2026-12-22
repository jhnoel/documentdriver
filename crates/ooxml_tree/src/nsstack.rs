use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NSStack resolves namespace prefixes for a Visitor: Scan reports nodes
/// without their ancestors' declarations, so a visitor that needs a
/// node's namespace keeps them here. Push in Start, Pop in End (once per
/// element, self-closing ones included). The zero value is ready to use;
/// in steady state it does not allocate. It keeps only bindings: a
/// visitor's own per-element state stays in the visitor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NSStack {
    /// every declaration in scope, outermost first
    pub(crate) binds: Vec<NsDecl>,
    /// how many binds each open element added
    pub(crate) marks: Vec<i64>,
}

impl NSStack {
    /// Push records the namespace declarations of element n (Node.Declarations)
    /// for n and its descendants.
    pub fn push(&mut self, n: Node) {
        todo!()
    }

    /// Pop drops the declarations of the innermost element pushed.
    pub fn pop(&mut self) {
        todo!()
    }

    /// Lookup returns the namespace URI bound to prefix ("" for the default
    /// namespace; "xml" is always bound) in the innermost scope pushed, and
    /// false when none is.
    pub fn lookup(&self, prefix: &str) -> Option<&'static str> {
        todo!()
    }

    /// Space returns the namespace URI of element n's name in the scope
    /// pushed so far (n itself pushed): "" for no namespace or an undeclared
    /// prefix.
    pub fn space(&self, n: Node) -> &'static str {
        todo!()
    }

    /// AttrNS returns the decoded value of element n's attribute whose
    /// namespace is uri and local name is local, resolving its prefix in the
    /// scope pushed so far ("" uri for an unprefixed attribute).
    pub fn attr_ns(&self, n: Node, uri: &str, local: &str) -> Option<std::borrow::Cow<'static, str>> {
        todo!()
    }
}
