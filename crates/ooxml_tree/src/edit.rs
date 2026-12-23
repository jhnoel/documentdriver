use crate::*;
use gostd::fmt::q;
use gostd::{Result, bail};
use ooxml_xmlscan::{decode_attr, decode_text, escape_attr, invalid_char_at, valid_q_name};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;

gostd::sentinel! {
    /// ErrNotElement is returned when an element operation is applied to another
    /// kind of node.
    pub fn err_not_element = "tree: not an element"
}

/// Attribute is an attribute's qualified name and decoded value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attribute {
    pub name: &'static str,
    pub value: Cow<'static, str>,
}

impl Node {
    /// Attrs returns the attributes of an element in document order, namespace
    /// declarations included, with decoded values.
    pub fn attrs(self) -> Vec<Attribute> {
        self.each_attr()
            .map(|a| Attribute {
                name: a.name,
                value: decode_attr(a.raw),
            })
            .collect()
    }

    /// findAttr returns the attribute with qualified name qname and its index.
    pub(crate) fn find_attr(self, qname: &str) -> Option<(Attr, usize)> {
        self.each_attr().zip(0..).find(|(a, _)| a.name == qname)
    }

    /// findAttrNS returns the attribute with namespace URI uri and local name
    /// local, and its index.
    pub(crate) fn find_attr_ns(self, uri: &str, local: &str) -> Option<(Attr, usize)> {
        self.each_attr().zip(0..).find(|(a, _)| {
            if decl_of(a.name).is_some() {
                return false;
            }
            let (p, l) = split_q_name(a.name);
            l == local
                && if p.is_empty() {
                    uri.is_empty()
                } else {
                    self.lookup_prefix(p).unwrap_or_default() == uri
                }
        })
    }

    /// Attr returns the decoded value of the attribute with qualified name qname
    /// as written (for example "r:id").
    pub fn attr(self, qname: &str) -> Option<Cow<'static, str>> {
        self.raw_attr(qname).map(decode_attr)
    }

    /// AttrNS returns the decoded value of the attribute with namespace URI uri
    /// ("" for an unprefixed attribute) and local name local.
    pub fn attr_ns(self, uri: &str, local: &str) -> Option<Cow<'static, str>> {
        self.find_attr_ns(uri, local)
            .map(|(a, _)| decode_attr(a.raw))
    }

    /// AttrRaw returns an attribute's value exactly as written between its
    /// quotes, references undecoded. The slice is the caller's.
    pub fn attr_raw(self, qname: &str) -> Option<&'static str> {
        self.find_attr(qname).map(|(a, _)| a.raw)
    }

    /// SetAttr sets the attribute qname to value. An existing attribute keeps
    /// its position, leading whitespace and quote character; only its value is
    /// re-escaped. A new attribute is appended after the last one, preceded by a
    /// single space and quoted like the element's existing attributes. Setting a
    /// value equal to the current decoded value changes nothing. A prefixed name
    /// must use a prefix declared in scope.
    pub fn set_attr(self, qname: &str, value: &str) -> Result<()> {
        if self.0.kind.get() != Kind::ElementNode {
            return Err(err_not_element());
        }
        if !valid_q_name(qname) {
            bail!("tree: invalid attribute name {}", q(qname));
        }
        let bad = invalid_char_at(value);
        if bad >= 0 {
            bail!(
                "tree: attribute {qname}: value has a character XML cannot represent at byte {bad}"
            );
        }
        if let Some((a, i)) = self.find_attr(qname) {
            if decode_attr(a.raw) == value {
                return Ok(());
            }
            let raw = keep(escape_attr(value, a.quote).into_owned());
            self.own_attr_list().borrow_mut()[i].raw = raw;
            self.attrs_changed();
            return Ok(());
        }
        let (p, _) = split_q_name(qname);
        if !p.is_empty()
            && decl_of(qname).is_none()
            && self.lookup_prefix(p).is_none()
            && self.hint(p).unwrap_or_default().is_empty()
        {
            let e = err_undeclared_prefix();
            bail!(wrap e; "tree: attribute {qname} on <{}>: {e} {}", self.qname(), q(p));
        }
        let quote = preferred_quote(self);
        let a = built_attr(
            intern(qname),
            quote,
            keep(escape_attr(value, quote).into_owned()),
        );
        self.own_attr_list().borrow_mut().push(a);
        self.attrs_changed();
        Ok(())
    }

    /// SetAttrNS sets the attribute with namespace URI uri and local name local.
    /// It reuses the existing attribute if there is one, else a prefix already
    /// bound to uri in scope; failing both it declares prefix on n itself.
    pub fn set_attr_ns(self, uri: &str, prefix: &str, local: &str, value: &str) -> Result<()> {
        if self.0.kind.get() != Kind::ElementNode {
            return Err(err_not_element());
        }
        if let Some((a, _)) = self.find_attr_ns(uri, local) {
            return self.set_attr(a.name, value);
        }
        if uri.is_empty() {
            return self.set_attr(local, value);
        }
        if let Some(p) = self.lookup_namespace(uri)
            && !p.is_empty()
        {
            return self.set_attr(&format!("{p}:{local}"), value);
        }
        if prefix.is_empty() {
            bail!(
                "tree: no prefix for namespace {} on <{}>",
                q(uri),
                self.qname()
            );
        }
        let decl = format!("xmlns:{prefix}");
        if let Some(got) = self.lookup_prefix(prefix)
            && got != uri
            && has_attr(self, &decl)
        {
            bail!(
                "tree: prefix {} already bound to {} on <{}>",
                q(prefix),
                q(got),
                self.qname()
            );
        }
        self.set_attr(&decl, uri)?;
        self.set_attr(&format!("{prefix}:{local}"), value)
    }

    /// RemoveAttr removes the attribute qname together with its leading
    /// whitespace. It reports whether the attribute existed.
    pub fn remove_attr(self, qname: &str) -> bool {
        let Some((_, i)) = self.find_attr(qname) else {
            return false;
        };
        self.own_attr_list().borrow_mut().remove(i);
        self.attrs_changed();
        true
    }
}

/// hasAttr reports whether node n has an attribute with qualified name qname.
pub(crate) fn has_attr(n: Node, qname: &str) -> bool {
    n.find_attr(qname).is_some()
}

/// preferredQuote returns the quote character of n's first attribute, or the
/// nearest ancestor's, defaulting to '"'.
pub(crate) fn preferred_quote(n: Node) -> u8 {
    let mut at = Some(n);
    while let Some(e) = at {
        if let Some(a) = e.first_attr() {
            return a.quote;
        }
        at = e.0.parent.get();
    }
    b'"'
}

/// NewElement builds a detached, empty element. prefix is the prefix to use
/// if no prefix for uri is in scope where it is inserted; when one is, the
/// element takes that prefix instead. Pass uri "" for an element in no
/// namespace.
pub fn new_element(uri: &str, prefix: &str, local: &str) -> Result<Node> {
    let name = if prefix.is_empty() {
        intern(local)
    } else {
        intern(&format!("{prefix}:{local}"))
    };
    if !valid_q_name(name) {
        bail!("tree: invalid element name {}", q(name));
    }
    let n = new_node();
    n.0.kind.set(Kind::ElementNode);
    for f in [F_SELF_CLOSE, F_TAG_DIRTY, F_DIRTY, F_OWN_ATTRS] {
        n.set(f, true);
    }
    n.ext().ns_hints.replace(Some(Rc::new([NsDecl {
        prefix: intern(prefix),
        uri: intern(uri),
    }])));
    n.set_name(name);
    Ok(n)
}

/// NewText builds a detached text node holding s, escaped. An empty s
/// gives an empty text node (its raw bytes are empty, not missing).
pub fn new_text(s: &str) -> Node {
    new_text_of(s, "")
}

/// new_text_of is new_text for a text that may be the start or the end of
/// raw, a text's raw bytes: it then shares them. What is kept is never freed,
/// so an operation that cuts a long text must not keep the rest again.
fn new_text_of(s: &str, raw: &'static str) -> Node {
    let n = new_node();
    n.0.kind.set(Kind::TextNode);
    n.set(F_DIRTY, true);
    let s = ooxml_xmlscan::escape_text(s);
    let kept = if raw.starts_with(&*s) {
        &raw[..s.len()]
    } else if raw.ends_with(&*s) {
        &raw[raw.len() - s.len()..]
    } else {
        keep(s.into_owned())
    };
    n.ext().raw.set(Some(kept));
    n
}

/// NewRaw builds a detached comment, PI, CDATA or text node from its raw
/// bytes (delimiters included), checking that they tokenise as one node of
/// that kind.
pub fn new_raw(kind: Kind, raw: &[u8]) -> Result<Node> {
    if !matches!(
        kind,
        Kind::TextNode | Kind::CommentNode | Kind::PINode | Kind::CDataNode
    ) {
        bail!("tree: NewRaw cannot build a {} node", kind.string());
    }
    let nodes = parse_fragment(raw, &BTreeMap::new())?;
    let [n] = nodes[..] else {
        bail!(
            "tree: {} is not a single {} node",
            gostd::strconv::quote_bytes(raw),
            kind.string()
        );
    };
    if n.0.kind.get() != kind {
        bail!(
            "tree: {} is not a single {} node",
            gostd::strconv::quote_bytes(raw),
            kind.string()
        );
    }
    // The one node spans all of raw.
    n.ext().raw.set(Some(n.span_()));
    n.0.src.set(None);
    n.set(F_DIRTY, true);
    Ok(n)
}

impl Node {
    /// Text returns the decoded character data of n's text and CDATA children.
    /// When one child holds it all and has no references or CRs, it is a
    /// substring of the source: nothing is copied.
    pub fn text(self) -> Cow<'static, str> {
        let mut parts = self
            .children_seq()
            .filter(|c| matches!(c.0.kind.get(), Kind::TextNode | Kind::CDataNode));
        let Some(first) = parts.next() else {
            return Cow::Borrowed("");
        };
        let mut all = first.data();
        for c in parts {
            all.to_mut().push_str(&c.data());
        }
        all
    }

    /// Data returns the decoded character data of a text or CDATA node, and ""
    /// for any other kind of node. Text without references or CRs is not
    /// copied.
    pub fn data(self) -> Cow<'static, str> {
        match self.0.kind.get() {
            Kind::TextNode => decode_text(self.raw_str()),
            Kind::CDataNode => {
                let r = self.raw_str();
                Cow::Borrowed(&r[9..r.len() - 3])
            }
            _ => Cow::Borrowed(""),
        }
    }

    /// SetText replaces all children of element n with a single text node
    /// holding s. If n already holds exactly that text, nothing changes.
    pub fn set_text(self, s: &str) -> Result<()> {
        self.set_text_from(s, self)
    }

    /// set_text_from is set_text for a text that may be a part of from's,
    /// whose bytes it then shares.
    pub fn set_text_from(self, s: &str, from: Node) -> Result<()> {
        if self.0.kind.get() != Kind::ElementNode {
            return Err(err_not_element());
        }
        let bad = invalid_char_at(s);
        if bad >= 0 {
            bail!("tree: text has a character XML cannot represent at byte {bad}");
        }
        if self.text() == s && !self.has_elements() {
            return Ok(());
        }
        let raw = match from.0.first.get() {
            Some(c) if c.0.kind.get() == Kind::TextNode => c.raw_str(),
            _ => "",
        };
        let mut at = self.0.first.take();
        while let Some(c) = at {
            at = c.0.next.take();
            c.0.parent.set(None);
            c.0.prev.set(None);
        }
        if !s.is_empty() {
            self.link(new_text_of(s, raw), None);
        }
        self.mark_dirty();
        Ok(())
    }

    /// isChild reports whether c is a child of n.
    pub(crate) fn is_child(self, c: Node) -> bool {
        c.0.parent.get() == Some(self)
    }

    /// canHold returns an error unless detached node c may be inserted as a child of n.
    pub(crate) fn can_hold(self, c: Node) -> Result<()> {
        if self.0.kind.get() != Kind::ElementNode {
            return Err(err_not_element());
        }
        if c.0.parent.get().is_some() {
            bail!("tree: node is already attached; remove it first");
        }
        if matches!(c.0.kind.get(), Kind::DocumentNode | Kind::DoctypeNode) {
            bail!("tree: cannot insert a {} node", c.0.kind.get().string());
        }
        let mut at = Some(self);
        while let Some(p) = at {
            if p == c {
                bail!("tree: cannot insert a node inside itself");
            }
            at = p.0.parent.get();
        }
        Ok(())
    }

    /// insertBefore inserts the detached node c before ref, a child of n (at
    /// the end when ref is nil), resolving c's namespace hints.
    pub(crate) fn insert_before_(self, c: Node, ref_: Option<Node>) -> Result<()> {
        self.can_hold(c)?;
        adopt(self, c)?;
        self.link(c, ref_);
        self.mark_dirty();
        Ok(())
    }

    /// refAt returns the child before which an insert at index i goes (nil at
    /// the end), and false when i is out of range. It is O(i).
    pub(crate) fn ref_at(self, i: i64) -> Option<Option<Node>> {
        if i < 0 {
            return None;
        }
        let mut i = i;
        let mut c = self.0.first.get();
        while let Some(n) = c.filter(|_| i > 0) {
            c = n.0.next.get();
            i -= 1;
        }
        (i == 0).then_some(c)
    }

    /// InsertAt inserts the detached node c as the i-th child of n (counting all
    /// child nodes, text included). Namespace hints on c are resolved against
    /// the declarations in scope at n. It walks to the i-th child: O(i).
    pub fn insert_at(self, i: i64, c: Node) -> Result<()> {
        self.can_hold(c)?;
        let Some(ref_) = self.ref_at(i) else {
            bail!("tree: index {i} out of range");
        };
        self.insert_before_(c, ref_)
    }

    /// AppendChild inserts c as the last child of n.
    pub fn append_child(self, c: Node) -> Result<()> {
        self.insert_before_(c, None)
    }

    /// InsertBefore inserts c immediately before ref, a child of n. A nil ref
    /// appends.
    pub fn insert_before(self, c: Node, ref_: impl Into<Option<Node>>) -> Result<()> {
        let ref_ = ref_.into();
        if ref_.is_some_and(|r| !self.is_child(r)) {
            bail!("tree: reference node is not a child");
        }
        self.insert_before_(c, ref_)
    }

    /// InsertAfter inserts c immediately after ref, a child of n.
    pub fn insert_after(self, c: Node, ref_: impl Into<Option<Node>>) -> Result<()> {
        let Some(ref_) = ref_.into().filter(|&r| self.is_child(r)) else {
            bail!("tree: reference node is not a child");
        };
        self.insert_before_(c, ref_.0.next.get())
    }

    /// RemoveChild detaches c from n. Surrounding whitespace text is left as it
    /// is.
    pub fn remove_child(self, c: impl Into<Option<Node>>) -> Result<()> {
        let Some(c) = c.into().filter(|&c| self.is_child(c)) else {
            bail!("tree: node is not a child");
        };
        self.unlink(c);
        self.mark_dirty();
        Ok(())
    }

    /// Remove detaches n from its parent.
    pub fn remove(self) -> Result<()> {
        match self.0.parent.get() {
            Some(p) => p.remove_child(self),
            None => bail!("tree: node has no parent"),
        }
    }

    /// ReplaceChild puts the detached node c where old is and detaches old.
    pub fn replace_child(self, c: Node, old: impl Into<Option<Node>>) -> Result<()> {
        let Some(old) = old.into().filter(|&o| self.is_child(o)) else {
            bail!("tree: node is not a child");
        };
        self.insert_before_(c, Some(old))?;
        self.remove_child(old)
    }

    /// InsertFragment parses frag (see ParseFragment) and inserts its nodes as
    /// children of n starting at index i. It returns the inserted nodes. Either
    /// all nodes are inserted or none.
    pub fn insert_fragment(
        self,
        i: i64,
        frag: &[u8],
        ns: &BTreeMap<String, String>,
    ) -> Result<Vec<Node>> {
        let nodes = parse_fragment(frag, ns)?;
        if self.0.kind.get() != Kind::ElementNode {
            return Err(err_not_element());
        }
        let Some(ref_) = self.ref_at(i) else {
            bail!("tree: index {i} out of range");
        };
        self.insert_nodes(&nodes, ref_)?;
        Ok(nodes)
    }

    /// insertNodes inserts nodes, detached and fresh from a parse, before ref
    /// (at the end when nil): all of them or, when one would not adopt, none.
    pub(crate) fn insert_nodes(self, nodes: &[Node], ref_: Option<Node>) -> Result<()> {
        for &c in nodes {
            adopt_check(self, c)?;
        }
        for &c in nodes {
            self.insert_before_(c, ref_)?; // cannot fail after adopt_check
        }
        Ok(())
    }

    /// ReplaceWithFragment replaces child old of n with the nodes parsed from
    /// frag and returns them.
    pub fn replace_with_fragment(
        self,
        old: impl Into<Option<Node>>,
        frag: &[u8],
        ns: &BTreeMap<String, String>,
    ) -> Result<Vec<Node>> {
        let Some(old) = old.into().filter(|&o| self.is_child(o)) else {
            bail!("tree: node is not a child");
        };
        let nodes = parse_fragment(frag, ns)?;
        if self.0.kind.get() != Kind::ElementNode {
            return Err(err_not_element());
        }
        self.insert_nodes(&nodes, Some(old))?;
        self.remove_child(old)?;
        Ok(nodes)
    }
}

/// adoptCheck reports whether adopt would fail, without changing c.
pub(crate) fn adopt_check(parent: Node, c: Node) -> Result<()> {
    if c.0.kind.get() != Kind::ElementNode {
        return Ok(());
    }
    for p in collect_undeclared(c) {
        if !p.is_empty() && c.hint(p).is_none() && parent.lookup_prefix(p).is_none() {
            let e = err_undeclared_prefix();
            bail!(wrap e; "tree: inserting <{}>: {e} {}", c.qname(), q(p));
        }
    }
    Ok(())
}

impl Node {
    /// Rename changes element n's local name, keeping its prefix (and so its
    /// namespace), its attributes and its children: w:t becomes w:delText.
    /// Renaming to the current name changes nothing.
    pub fn rename(self, local: &str) -> Result<()> {
        if self.0.kind.get() != Kind::ElementNode {
            return Err(err_not_element());
        }
        let (prefix, cur) = split_q_name(self.qname());
        if local == cur {
            return Ok(());
        }
        let name = if prefix.is_empty() {
            local.to_string()
        } else {
            format!("{prefix}:{local}")
        };
        if !valid_q_name(&name) || local.contains(':') {
            bail!("tree: invalid element name {}", q(&name));
        }
        self.set_name(intern(&name));
        self.set(F_END_LOST, true);
        self.set(F_TAG_DIRTY, true);
        self.mark_dirty();
        Ok(())
    }
}
