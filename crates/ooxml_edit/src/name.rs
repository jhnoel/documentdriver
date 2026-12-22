use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NS is a namespace family: the URIs that mean the same vocabulary
/// (transitional first, then strict), the prefix a new element takes when
/// none of them is in scope, and the prefix of the vocabulary's table in
/// internal/ooxml/schema ("p", "a", "w"; "" for a namespace that is not
/// tabulated, such as relationships).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NS {
    pub uris: Vec<String>,
    pub prefix: String,
    pub table: String,
}

impl NS {
    /// Name returns the element name local in the family.
    pub fn name(&self, local: &str) -> Name {
        todo!()
    }

    /// Has reports whether n is an element in one of the family's URIs.
    pub fn has(&self, n: impl Into<Option<Node>>) -> bool {
        todo!()
    }

    /// Is reports whether n is the element local in the family.
    pub fn is(&self, n: impl Into<Option<Node>>, local: &str) -> bool {
        todo!()
    }
}

/// REL is the relationships namespace of r:id, r:embed and r:link
/// attributes, shared by every OOXML vocabulary.
// PORT: the Go variable REL (name.go:34); use a LazyLock or thread_local if building it per call costs.
pub fn rel() -> NS {
    todo!()
}

/// Name is an element name: a namespace family and a local name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Name {
    pub(crate) ns: NS,
    pub(crate) local: String,
}

/// Q returns an element name in a single namespace uri, which no schema
/// table covers.
pub fn q(uri: &str, prefix: &str, local: &str) -> Name {
    todo!()
}

impl Name {
    /// Local returns the local name.
    pub fn local(&self) -> String {
        todo!()
    }

    /// NS returns the name's namespace family.
    pub fn ns(&self) -> NS {
        todo!()
    }

    /// String returns the name with the family's prefix: p:sp.
    pub fn string(&self) -> String {
        todo!()
    }

    /// Matches reports whether e is an element with this name.
    pub fn matches(&self, e: impl Into<Option<Node>>) -> bool {
        todo!()
    }

    /// newIn returns a new, empty element with this name for insertion under
    /// at: in the family's URI in scope there (transitional or strict), else
    /// its first, with the family's prefix.
    pub(crate) fn new_in(&self, at: Node) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

/// Path is a sequence of child element names from a handle's element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Path(pub Vec<Name>);

impl Path {
    /// String joins the path's names with slashes.
    pub fn string(&self) -> String {
        todo!()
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
    pub(crate) fn table(&self, e: impl Into<Option<Node>>) -> String {
        todo!()
    }

    /// Remap maps each namespace URI in ns (prefix to URI, as for
    /// tree.ParseFragment) that is the first URI of one of the families to the
    /// member of that family declared at c, so new elements reuse the
    /// document's own namespace (transitional or strict).
    pub fn remap(&self, c: Node, ns: &std::collections::BTreeMap<String, String>) -> std::collections::BTreeMap<String, String> {
        todo!()
    }
}

/// inScope returns every namespace declaration in scope at e, by prefix,
/// so that a copy of e parses and re-inserts with the same bindings.
pub(crate) fn in_scope(e: Node) -> std::collections::BTreeMap<String, String> {
    todo!()
}
