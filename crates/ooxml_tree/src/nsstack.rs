use crate::*;
use ooxml_xmlscan::decode_attr;
use std::borrow::Cow;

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
    pub(crate) marks: Vec<usize>,
}

impl NSStack {
    /// Push records the namespace declarations of element n (Node.Declarations)
    /// for n and its descendants.
    pub fn push(&mut self, n: Node) {
        let before = self.binds.len();
        n.declarations(&mut |prefix, uri| self.binds.push(NsDecl { prefix, uri }));
        self.marks.push(self.binds.len() - before);
    }

    /// Pop drops the declarations of the innermost element pushed.
    pub fn pop(&mut self) {
        if let Some(nb) = self.marks.pop() {
            self.binds.truncate(self.binds.len() - nb);
        }
    }

    /// Lookup returns the namespace URI bound to prefix ("" for the default
    /// namespace; "xml" is always bound) in the innermost scope pushed, and
    /// false when none is.
    pub fn lookup(&self, prefix: &str) -> Option<&'static str> {
        match prefix {
            "xml" => return Some(XML_NAMESPACE),
            "xmlns" => return Some(XMLNS_NAMESPACE),
            _ => {}
        }
        let d = self.binds.iter().rev().find(|d| d.prefix == prefix)?;
        (!prefix.is_empty() || !d.uri.is_empty()).then_some(d.uri)
    }

    /// Space returns the namespace URI of element n's name in the scope
    /// pushed so far (n itself pushed): "" for no namespace or an undeclared
    /// prefix.
    pub fn space(&self, n: Node) -> &'static str {
        self.lookup(n.prefix()).unwrap_or_default()
    }

    /// AttrNS returns the decoded value of element n's attribute whose
    /// namespace is uri and local name is local, resolving its prefix in the
    /// scope pushed so far ("" uri for an unprefixed attribute).
    pub fn attr_ns(&self, n: Node, uri: &str, local: &str) -> Option<Cow<'static, str>> {
        let a = n.each_attr().find(|a| {
            if decl_of(a.name).is_some() {
                return false;
            }
            let (p, l) = split_q_name(a.name);
            l == local
                && if p.is_empty() {
                    uri.is_empty()
                } else {
                    self.lookup(p) == Some(uri)
                }
        })?;
        Some(decode_attr(a.raw))
    }
}
