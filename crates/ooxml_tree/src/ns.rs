use crate::*;
use gostd::fmt::q;
use gostd::strings::same;
use gostd::{Result, bail};
use ooxml_xmlscan::{decode_attr, escape_attr};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};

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
pub(crate) fn decl_of(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("xmlns")?;
    if rest.is_empty() {
        Some("")
    } else {
        rest.strip_prefix(':')
    }
}

/// An attribute of a start tag being read: its name and raw value.
#[derive(Copy, Clone)]
pub(crate) struct TagAttr<'a> {
    pub(crate) name: &'a str,
    pub(crate) raw: &'a str,
}

/// Scopes holds the namespace declarations of the open elements of a parse.
#[derive(Default)]
pub(crate) struct Scopes<'a> {
    /// Every declaration in scope, outermost first.
    binds: Vec<Bind<'a>>,
    /// The innermost declaration of each prefix, in binds: read when there
    /// are too many to look through.
    heads: HashMap<&'a str, Option<usize>>,
    /// The number of each namespace that uri_id was asked for.
    ids: HashMap<Cow<'a, str>, usize>,
}

/// The number of declarations in scope up to which lookup looks through them.
const FEW_BINDS: usize = 48;

/// What lookup_bind gives for the reserved prefixes instead of a place in
/// binds. No declaration binds another prefix to their namespaces.
const XML_BIND: usize = usize::MAX;
const XMLNS_BIND: usize = usize::MAX - 1;

/// A namespace declaration in scope.
struct Bind<'a> {
    prefix: &'a str,
    uri: Cow<'a, str>,
    /// The number of uri in ids, 0 before it was asked for.
    id: usize,
    /// The declaration of the same prefix it shadows, in binds.
    outer: Option<usize>,
}

impl<'a> Scopes<'a> {
    /// lookup returns the namespace URI bound to prefix, and whether it is bound.
    pub(crate) fn lookup(&self, prefix: &str) -> Option<&str> {
        self.lookup_bind(prefix).map(|bind| self.uri(bind))
    }

    /// lookup_bind returns the place in binds of the declaration of prefix.
    fn lookup_bind(&self, prefix: &str) -> Option<usize> {
        match prefix {
            "xml" => return Some(XML_BIND),
            "xmlns" => return Some(XMLNS_BIND),
            _ => {}
        }
        if self.binds.len() <= FEW_BINDS {
            return self.binds.iter().rposition(|b| same(b.prefix, prefix));
        }
        self.heads.get(prefix).and_then(|&i| i)
    }

    /// uri returns the namespace of what lookup_bind gave.
    fn uri(&self, bind: usize) -> &str {
        match bind {
            XML_BIND => XML_NAMESPACE,
            XMLNS_BIND => XMLNS_NAMESPACE,
            _ => &self.binds[bind].uri,
        }
    }

    /// uri_id returns a number for the namespace of what lookup_bind gave,
    /// the same for equal namespaces only. A namespace can be as long as the
    /// document: it is read once for each declaration, not each comparison.
    fn uri_id(&mut self, bind: usize) -> usize {
        let Some(b) = self.binds.get_mut(bind) else {
            return bind; // a reserved prefix
        };
        if b.id == 0 {
            b.id = match self.ids.get(&b.uri) {
                Some(&id) => id,
                None => {
                    let id = self.ids.len() + 1;
                    self.ids.insert(b.uri.clone(), id);
                    id
                }
            };
        }
        b.id
    }

    /// bind adds a declaration to the innermost scope.
    pub(crate) fn bind(&mut self, prefix: &'a str, uri: Cow<'a, str>) {
        let outer = self.heads.insert(prefix, Some(self.binds.len())).flatten();
        self.binds.push(Bind {
            prefix,
            uri,
            id: 0,
            outer,
        });
    }

    /// len returns the number of declarations in scope.
    pub(crate) fn len(&self) -> usize {
        self.binds.len()
    }

    /// unwind drops the declarations made since there were len.
    pub(crate) fn unwind(&mut self, len: usize) {
        for b in self.binds.drain(len..).rev() {
            self.heads.insert(b.prefix, b.outer);
        }
    }

    /// checkElement enforces namespace well-formedness on the element named
    /// qname with attributes attrs, in the scope of its parent, and adds its
    /// own declarations to it. In fragment mode undeclared prefixes are
    /// allowed: they are resolved on insertion. decls and prefixed are how
    /// many of attrs declare a namespace, and how many others have a prefix.
    pub(crate) fn check_element(
        &mut self,
        qname: &str,
        attrs: &[TagAttr<'a>],
        (decls, prefixed): (usize, usize),
        fragment: bool,
    ) -> Result<()> {
        for a in if decls > 0 { attrs } else { &[] } {
            let Some(p) = decl_of(a.name) else { continue };
            let uri = decode_attr(a.raw);
            if p == "xmlns" {
                bail!("xml: <{qname}>: the xmlns prefix cannot be declared");
            } else if (p == "xml") != (uri == XML_NAMESPACE) {
                bail!("xml: <{qname}>: invalid binding of the xml namespace");
            } else if !p.is_empty() && uri.is_empty() {
                bail!("xml: <{qname}>: prefix {p} bound to empty namespace");
            } else if uri == XMLNS_NAMESPACE {
                bail!("xml: <{qname}>: the xmlns namespace cannot be bound");
            }
            self.bind(p, uri);
        }
        let (p, _) = split_q_name(qname);
        if !p.is_empty() && !fragment && self.lookup(p).is_none() {
            let e = err_undeclared_prefix();
            bail!(wrap e; "xml: <{qname}>: {e} {}", q(p));
        }
        if prefixed == 0 {
            return Ok(());
        }
        // Expanded names of the prefixed attributes, to find duplicates: an
        // element has few, so a list beats a set per element.
        let mut few: [(usize, &str); 8] = [(0, ""); 8];
        let mut n = 0;
        let mut many = HashSet::new();
        for a in attrs {
            if decl_of(a.name).is_some() {
                continue;
            }
            let (p, local) = split_q_name(a.name);
            if p.is_empty() {
                continue;
            }
            let Some(bind) = self.lookup_bind(p) else {
                if fragment {
                    continue;
                }
                let e = err_undeclared_prefix();
                bail!(wrap e; "xml: <{qname}>: attribute {}: {e} {}", a.name, q(p));
            };
            let dup = if prefixed <= few.len() {
                let dup = few[..n].iter().any(|&(other, name)| {
                    same(name, local) && (other == bind || self.uri_id(other) == self.uri_id(bind))
                });
                few[n] = (bind, local);
                n += 1;
                dup
            } else {
                !many.insert((self.uri_id(bind), local))
            };
            if dup {
                let uri = self.uri(bind);
                bail!("xml: <{qname}>: duplicate attribute {{{uri}}}{local}");
            }
        }
        Ok(())
    }
}

impl Node {
    /// LookupPrefix returns the namespace URI bound to prefix ("" for the default
    /// namespace) in scope at n, which may be an element or any node inside one.
    pub fn lookup_prefix(self, prefix: &str) -> Option<&'static str> {
        match prefix {
            "xml" => return Some(XML_NAMESPACE),
            "xmlns" => return Some(XMLNS_NAMESPACE),
            _ => {}
        }
        let mut at = Some(self);
        while let Some(e) = at {
            at = e.0.parent.get();
            if e.0.kind.get() != Kind::ElementNode {
                continue;
            }
            if let Some(uri) = e.declared(prefix) {
                // xmlns="" undeclares the default
                return (!prefix.is_empty() || !uri.is_empty()).then_some(uri);
            }
            if at.is_none() {
                // A detached subtree resolves the prefixes it was given
                // (ParseFragment's ns, NewElement's own) until it is
                // inserted, when they are resolved against the document.
                return e.hint(prefix).filter(|uri| !uri.is_empty());
            }
        }
        None
    }

    /// decl_at returns the i-th namespace declaration on element n.
    fn decl_at(self, i: usize) -> Option<NsDecl> {
        if !self.has(F_DECLS) {
            return None;
        }
        self.0.x.get()?.ns.borrow().get(i).copied()
    }

    /// declared returns the namespace element n itself declares prefix for.
    fn declared(self, prefix: &str) -> Option<&'static str> {
        if !self.has(F_DECLS) {
            return None;
        }
        self.0
            .x
            .get()?
            .ns
            .borrow()
            .iter()
            .find(|d| same(d.prefix, prefix))
            .map(|d| d.uri)
    }

    /// declared_below reports whether n or a node between it and its
    /// ancestor e declares prefix.
    fn declared_below(self, e: Node, prefix: &str) -> bool {
        let mut at = Some(self);
        while let Some(n) = at.filter(|&n| n != e) {
            if n.declared(prefix).is_some() {
                return true;
            }
            at = n.0.parent.get();
        }
        false
    }

    /// Declarations calls f with each namespace declaration on element n, in
    /// document order: the declared prefix ("" for the default namespace) and
    /// the URI, decoded.
    pub fn declarations(self, f: &mut dyn FnMut(&'static str, &'static str)) {
        let mut i = 0;
        while let Some(d) = self.decl_at(i) {
            f(d.prefix, d.uri);
            i += 1;
        }
    }

    /// LookupNamespace returns a prefix bound to uri in scope at n and not
    /// shadowed by a nearer declaration. A non-empty prefix is preferred over
    /// the default namespace, since only prefixed names can be used for
    /// attributes; ok is false if uri is not in scope.
    pub fn lookup_namespace(self, uri: &str) -> Option<&'static str> {
        if uri == XML_NAMESPACE {
            return Some("xml");
        }
        let mut default = None;
        // The declaration of uri for a prefix counts when none nearer shadows
        // it, that is when the prefix resolves to it from n.
        let mut at = Some(self);
        while let Some(e) = at {
            let mut i = 0;
            while let Some(d) = e.decl_at(i) {
                i += 1;
                if d.uri != uri || self.declared_below(e, d.prefix) {
                    continue;
                }
                if !d.prefix.is_empty() {
                    return Some(d.prefix);
                }
                default = Some("");
            }
            at = e.0.parent.get();
        }
        default
    }
}

/// adopt resolves the namespace hints of a detached subtree c that is being
/// inserted under parent: each prefix used in c but declared neither inside c
/// nor at parent is either renamed to an in-scope prefix for the same URI or
/// declared on c.
pub(crate) fn adopt(parent: Node, c: Node) -> Result<()> {
    if c.0.kind.get() != Kind::ElementNode {
        return Ok(());
    }
    let mut renames = Vec::new();
    let mut declare = Vec::new();
    for p in collect_undeclared(c) {
        let Some(uri) = c.hint(p) else {
            // Unprefixed names simply take the default in scope, if any.
            if p.is_empty() || parent.lookup_prefix(p).is_some() {
                continue;
            }
            let e = err_undeclared_prefix();
            bail!(wrap e; "tree: inserting <{}>: {e} {}", c.qname(), q(p));
        };
        let got = parent.lookup_prefix(p);
        if got == Some(uri) || p.is_empty() && uri.is_empty() && got.is_none() {
            continue;
        }
        if !(p.is_empty() && uri.is_empty())
            && let Some(to) = parent.lookup_namespace(uri)
            && !to.is_empty()
            && !declared_inside(c, to)
        {
            renames.push((p, to));
            continue;
        }
        declare.push((p, uri));
    }
    for (from, to) in renames {
        rename_prefix(c, from, to);
    }
    for (p, uri) in declare {
        let name = if p.is_empty() {
            "xmlns"
        } else {
            intern(&format!("xmlns:{p}"))
        };
        let quote = preferred_quote(c);
        let raw = keep_cow(escape_attr(uri, quote));
        c.own_attr_list()
            .borrow_mut()
            .push(built_attr(name, quote, raw));
        c.attrs_changed();
    }
    if let Some(x) = c.0.x.get() {
        x.ns_hints.replace(None);
    }
    Ok(())
}

/// collectUndeclared returns the prefixes used for element or attribute names in
/// n's subtree that the subtree itself does not declare.
pub(crate) fn collect_undeclared(c: Node) -> BTreeSet<&'static str> {
    let mut used = BTreeSet::new();
    // The prefixes declared around the node visited, and how many each
    // open element that declares any added.
    let mut decls: Vec<&'static str> = Vec::new();
    let mut marks: Vec<(Node, usize)> = Vec::new();
    let mut n = c;
    loop {
        if n.0.kind.get() == Kind::ElementNode {
            if n.has(F_DECLS) {
                marks.push((n, decls.len()));
                n.declarations(&mut |p, _| decls.push(p));
            }
            let mut add = |p: &'static str| {
                if p != "xml" && p != "xmlns" && !decls.contains(&p) {
                    used.insert(p);
                }
            };
            add(n.prefix());
            for a in n.each_attr().filter(|a| decl_of(a.name).is_none()) {
                let (p, _) = split_q_name(a.name);
                if !p.is_empty() {
                    add(p);
                }
            }
        }
        if let Some(first) = n.0.first.get() {
            n = first;
            continue;
        }
        loop {
            if let Some((_, len)) = marks.pop_if(|m| m.0 == n) {
                decls.truncate(len);
            }
            if n == c {
                return used;
            }
            if let Some(next) = n.0.next.get() {
                n = next;
                break;
            }
            let Some(parent) = n.0.parent.get() else {
                return used;
            };
            n = parent;
        }
    }
}

/// declaredInside reports whether any element in n's subtree declares prefix.
pub(crate) fn declared_inside(n: Node, prefix: &str) -> bool {
    declares(n, prefix) || n.descendants().any(|c| declares(c, prefix))
}

/// renamePrefix rewrites names using prefix from (undeclared in n) to use
/// prefix to, stopping where a nested declaration of from shadows it.
pub(crate) fn rename_prefix(n: Node, from: &str, to: &str) {
    let rename = |q: &str| {
        let (p, l) = split_q_name(q);
        if p != from {
            return None;
        }
        Some(if to.is_empty() {
            intern(l)
        } else {
            intern(&format!("{to}:{l}"))
        })
    };
    let mut at = Some(n);
    while let Some(e) = at {
        let inside = e.0.kind.get() == Kind::ElementNode && !declares(e, from);
        at = e.next_within(n, inside);
        if !inside {
            continue;
        }
        if let Some(name) = rename(e.qname()) {
            e.set_name(name);
            e.set(F_END_LOST, true);
            e.set(F_TAG_DIRTY, true);
            e.mark_dirty();
        }
        // Unprefixed attributes are in no namespace.
        let uses = |a: &Attr| decl_of(a.name).is_none() && split_q_name(a.name).0 == from;
        if !from.is_empty() && e.each_attr().any(|a| uses(&a)) {
            for a in e
                .own_attr_list()
                .borrow_mut()
                .iter_mut()
                .filter(|a| uses(a))
            {
                a.name = rename(a.name).unwrap_or(a.name);
            }
            e.attrs_changed();
        }
    }
}

/// declares reports whether element n itself declares prefix ("" for the
/// default namespace).
pub(crate) fn declares(n: Node, prefix: &str) -> bool {
    n.declared(prefix).is_some()
}
