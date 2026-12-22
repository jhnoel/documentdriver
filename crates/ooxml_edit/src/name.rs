use gostd::Result;
use ooxml_tree::{Kind, Node};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

/// NS is a namespace family: the URIs that mean the same vocabulary
/// (transitional first, then strict), the prefix a new element takes when
/// none of them is in scope, and the prefix of the vocabulary's table in
/// internal/ooxml/schema ("p", "a", "w"; "" for a namespace that is not
/// tabulated, such as relationships).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NS {
    pub uris: &'static [&'static str],
    pub prefix: &'static str,
    pub table: &'static str,
}

impl NS {
    /// Name returns the element name local in the family.
    pub fn name(&self, local: impl Into<Cow<'static, str>>) -> Name {
        Name {
            ns: *self,
            local: local.into(),
        }
    }

    /// Has reports whether n is an element in one of the family's URIs.
    pub fn has(&self, n: impl Into<Option<Node>>) -> bool {
        n.into()
            .is_some_and(|n| n.kind() == Kind::ElementNode && self.uris.contains(&n.space()))
    }

    /// Is reports whether n is the element local in the family.
    pub fn is(&self, n: impl Into<Option<Node>>, local: &str) -> bool {
        n.into().is_some_and(|n| {
            n.kind() == Kind::ElementNode && n.local_is(local) && self.uris.contains(&n.space())
        })
    }

    /// uri_at returns the family's first URI with a prefix in scope at e,
    /// else its first.
    pub(crate) fn uri_at(&self, e: Node) -> &'static str {
        let in_scope = self.uris.iter().find(|u| e.lookup_namespace(u).is_some());
        in_scope.or(self.uris.first()).copied().unwrap_or("")
    }
}

/// REL is the relationships namespace of r:id, r:embed and r:link
/// attributes, shared by every OOXML vocabulary.
pub const REL: NS = NS {
    uris: &[
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        "http://purl.oclc.org/ooxml/officeDocument/relationships",
    ],
    prefix: "r",
    table: "",
};

/// Name is an element name: a namespace family and a local name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Name {
    pub(crate) ns: NS,
    pub(crate) local: Cow<'static, str>,
}

/// Q returns an element name in a single namespace uri, which no schema
/// table covers. Its one-URI family lives as long as the process, like the tree's nodes.
pub fn q(uri: &'static str, prefix: &'static str, local: impl Into<Cow<'static, str>>) -> Name {
    NS {
        uris: Box::leak(Box::new([uri])),
        prefix,
        table: "",
    }
    .name(local)
}

impl Name {
    /// Local returns the local name.
    pub fn local(&self) -> &str {
        &self.local
    }

    /// NS returns the name's namespace family.
    pub fn ns(&self) -> NS {
        self.ns
    }

    /// String returns the name with the family's prefix: p:sp.
    pub fn string(&self) -> String {
        self.to_string()
    }

    /// Matches reports whether e is an element with this name.
    pub fn matches(&self, e: impl Into<Option<Node>>) -> bool {
        self.ns.is(e, &self.local)
    }

    /// newIn returns a new, empty element with this name for insertion under
    /// at: in the family's URI in scope there (transitional or strict), else
    /// its first, with the family's prefix.
    pub(crate) fn new_in(&self, at: Node) -> Result<Node> {
        ooxml_tree::new_element(self.ns.uri_at(at), self.ns.prefix, &self.local)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.ns.prefix, self.local)
    }
}

/// Path is a sequence of child element names from a handle's element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Path(pub Vec<Name>);

impl Path {
    /// String joins the path's names with slashes.
    pub fn string(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, n) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str("/")?;
            }
            n.fmt(f)?;
        }
        Ok(())
    }
}

/// Vocab is the namespace families a format writes: the tabulated ones
/// whose child orders place inserts, and the others whose URIs a fragment
/// is mapped to (relationships).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Vocab(pub Vec<NS>);

impl Vocab {
    /// table returns the schema table prefix of element e, "" when e is in no
    /// tabulated family.
    pub(crate) fn table(&self, e: Node) -> &'static str {
        self.0
            .iter()
            .find(|ns| !ns.table.is_empty() && ns.has(e))
            .map_or("", |ns| ns.table)
    }

    /// Remap maps each namespace URI in ns (prefix to URI, as for
    /// tree.ParseFragment) that is the first URI of one of the families to the
    /// member of that family declared at c, so new elements reuse the
    /// document's own namespace (transitional or strict).
    pub fn remap(&self, c: Node, ns: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut out = ns.clone();
        for uri in out.values_mut() {
            let was = std::mem::take(uri);
            let mut now = None;
            for fam in self
                .0
                .iter()
                .filter(|fam| fam.uris.first().is_some_and(|u| *u == was))
            {
                now = fam
                    .uris
                    .iter()
                    .find(|u| c.lookup_namespace(u).is_some())
                    .or(now);
            }
            *uri = now.map_or(was, |u| u.to_string());
        }
        out
    }
}

/// inScope returns every namespace declaration in scope at e, by prefix,
/// so that a copy of e parses and re-inserts with the same bindings.
pub(crate) fn in_scope(e: Node) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for p in crate::ancestors(e) {
        p.declarations(&mut |prefix, uri| {
            if !out.contains_key(prefix) {
                out.insert(prefix.to_string(), uri.to_string());
            }
        });
    }
    out
}
