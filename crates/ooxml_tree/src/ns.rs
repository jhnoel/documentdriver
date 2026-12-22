use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// XMLNamespace is the namespace bound to the reserved prefix "xml".
pub const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

pub(crate) const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";

gostd::sentinel! {
    /// ErrUndeclaredPrefix is returned when a name uses a prefix that no
    /// declaration in scope binds.
    pub fn err_undeclared_prefix = "undeclared namespace prefix"
}

/// declOf reports whether attribute name declares a namespace, and for which
/// prefix ("" for the default namespace).
pub(crate) fn decl_of(name: &str) -> Option<String> {
    todo!()
}

/// scope is a chain of namespace declarations.
#[derive(Clone)]
pub(crate) struct Scope {
    pub(crate) parent: Rc<Scope>,
    pub(crate) decls: std::collections::BTreeMap<String, String>,
}

impl Scope {
    /// lookup returns the namespace URI bound to prefix, and whether it is bound.
    pub(crate) fn lookup(&self, prefix: &str) -> Option<String> {
        todo!()
    }
}

/// checkNamespaces enforces namespace well-formedness below n. In fragment
/// mode undeclared prefixes are allowed: they are resolved on insertion.
pub(crate) fn check_namespaces(n: Node, parent: Option<&Rc<Scope>>, fragment: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkElement enforces namespace well-formedness on element c, in
/// scope parent, and returns the scope of its children.
pub(crate) fn check_element(c: Node, parent: &Rc<Scope>, fragment: bool) -> std::result::Result<Rc<Scope>, gostd::Error> {
    todo!()
}

impl Node {
    /// LookupPrefix returns the namespace URI bound to prefix ("" for the default
    /// namespace) in scope at n, which may be an element or any node inside one.
    pub fn lookup_prefix(self, prefix: &str) -> Option<&'static str> {
        todo!()
    }

    /// Declarations calls f with each namespace declaration on element n, in
    /// document order: the declared prefix ("" for the default namespace) and
    /// the URI, decoded.
    pub fn declarations(self, f: &mut dyn FnMut(&str, &str)) {
        todo!()
    }

    /// LookupNamespace returns a prefix bound to uri in scope at n and not
    /// shadowed by a nearer declaration. A non-empty prefix is preferred over
    /// the default namespace, since only prefixed names can be used for
    /// attributes; ok is false if uri is not in scope.
    pub fn lookup_namespace(self, uri: &str) -> Option<&'static str> {
        todo!()
    }
}

/// adopt resolves the namespace hints of a detached subtree c that is being
/// inserted under parent: each prefix used in c but declared neither inside c
/// nor at parent is either renamed to an in-scope prefix for the same URI or
/// declared on c.
pub(crate) fn adopt(parent: Node, c: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// collectUndeclared records prefixes used for element or attribute names in
/// n's subtree that the subtree itself does not declare.
pub(crate) fn collect_undeclared(n: Node, sc: Option<&Rc<Scope>>, used: &mut std::collections::BTreeMap<String, bool>) {
    todo!()
}

/// declaredInside reports whether any element in n's subtree declares prefix.
pub(crate) fn declared_inside(n: Node, prefix: &str) -> bool {
    todo!()
}

/// renamePrefix rewrites names using prefix from (undeclared in n) to use
/// prefix to, stopping where a nested declaration of from shadows it.
pub(crate) fn rename_prefix(n: Node, from: &str, to: &str) {
    todo!()
}

/// declares reports whether element n itself declares prefix ("" for the
/// default namespace).
pub(crate) fn declares(n: Node, prefix: &str) -> bool {
    todo!()
}
