use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PackageRelsName is the part name of the package-level relationships.
pub const PACKAGE_RELS_NAME: &str = "/_rels/.rels";

/// Relationship is one <Relationship> entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Relationship {
    pub id: String,
    pub type_: String,
    pub target: String,
    /// "External", or "" for internal targets
    pub target_mode: String,
}

impl Relationship {
    /// External reports whether the relationship targets something outside the
    /// package.
    pub fn external(&self) -> bool {
        todo!()
    }
}

/// Rels is the relationships part of one source part, edited through its
/// tree. A source without a relationships part has an empty Rels; the part is
/// created on the first Add.
#[derive(Clone, Default)]
pub struct Rels {
    pub(crate) pkg: Option<Rc<Package>>,
    /// source part name, "/" for the package
    pub(crate) source: String,
    /// relationships part name
    pub(crate) name: String,
    pub(crate) doc: Cell<Option<Document>>,
    /// next caches NextID after Add: the id it returns while the
    /// relationship Add added is still the root's last element (the
    /// highest id is then still that one's).
    pub(crate) next: Cell<NextID>,
    /// byID indexes the Relationship elements by id, the first of each id
    /// in document order, for Get. It is built on demand and only trusted
    /// after a check (see lookup), so tree edits that bypass Add and
    /// Remove cannot make it answer wrongly.
    pub(crate) by_id: RefCell<std::collections::BTreeMap<String, Node>>,
}

/// nextID is a cached NextID and the element it holds for.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct NextID {
    pub(crate) id: i64,
    /// the relationship Add added with id-1
    pub(crate) last: Option<Node>,
}

/// lastElement reports whether no element follows e among its siblings.
pub(crate) fn last_element(e: Node) -> bool {
    todo!()
}

/// RelsName returns the relationships part name for a source part ("/" for
/// the package itself).
pub fn rels_name(source: &str) -> String {
    todo!()
}

impl Package {
    /// Rels returns the relationships of source ("/" for the package).
    pub fn rels(self: &Rc<Self>, source: &str) -> std::result::Result<Rc<Rels>, gostd::Error> {
        todo!()
    }
}

impl Rels {
    /// Name returns the relationships part name.
    pub fn name(&self) -> String {
        todo!()
    }

    /// elements returns the Relationship elements of the relationships document, or nil without one.
    pub(crate) fn elements(&self) -> Vec<Node> {
        todo!()
    }
}

/// relOf converts a Relationship element into its Relationship value.
pub(crate) fn rel_of(e: Node) -> Relationship {
    todo!()
}

impl Rels {
    /// All returns the relationships in document order.
    pub fn all(&self) -> Vec<Relationship> {
        todo!()
    }

    /// Get returns the relationship with the given id.
    pub fn get(&self, id: &str) -> Option<Relationship> {
        todo!()
    }

    /// lookup returns the first Relationship element with the given id, or
    /// nil. It answers from the id index when the indexed element is still a
    /// child of the root with that id, and otherwise rebuilds the index, so
    /// n lookups on an unchanged part cost one scan instead of n.
    pub(crate) fn lookup(&self, id: &str) -> Option<Node> {
        todo!()
    }

    /// ByType returns the relationships of the given type.
    pub fn by_type(&self, rel_type: &str) -> Vec<Relationship> {
        todo!()
    }

    /// TargetPart resolves an internal relationship's target to a part name.
    pub fn target_part(&self, rel: &Relationship) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// NextID returns the next free id of the form rIdN: one more than the
    /// largest N in use, so an id is never reused within a part.
    pub fn next_id(&self) -> String {
        todo!()
    }

    /// Add appends a relationship with the next free id and returns the id. An
    /// external target gets TargetMode="External".
    pub fn add(&self, rel_type: &str, target: &str, external: bool) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// Remove deletes the relationship with the given id. It reports whether it
    /// existed.
    pub fn remove(&self, id: &str) -> bool {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrNoRelationship is SetTarget's error for an id the relationships
    /// part does not have (or a source with no relationships part).
    pub fn err_no_relationship = "opc: no such relationship"
}

impl Rels {
    /// SetTarget sets the Target of relationship id, changing that attribute
    /// alone (its quote is kept; a target equal to the current one changes
    /// nothing). It never creates a relationships part: an id the part does
    /// not have is ErrNoRelationship. The caller declares the relationships
    /// part in its write set.
    pub fn set_target(&self, id: &str, target: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// create makes an empty relationships part modelled on the package's own
    /// /_rels/.rels: the same prolog and root element with its namespace
    /// declarations, and no children.
    pub(crate) fn create(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

gostd::sentinel! {
    /// errNoPackageRels is the cause (errors.Is) of every failure to add a
    /// relationship that needs a relationships part the package cannot have
    /// without /_rels/.rels: the package's own, or a new part's, which is
    /// modelled on it. opc never makes the part the input lacked. No tool
    /// reaches it: a package without /_rels/.rels names no main part and does
    /// not open (ruling C-batch3-2).
    pub(crate) fn err_no_package_rels = "opc: package has no /_rels/.rels"
}

/// noModelRels is the failure to create a part's relationships part in a
/// package with no /_rels/.rels to model it on; it is errNoPackageRels.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NoModelRels {
}

impl gostd::ErrorValue for NoModelRels {
    fn message(&self) -> String {
        todo!()
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        todo!()
    }
}
