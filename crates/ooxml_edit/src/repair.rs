use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MC is the markup-compatibility namespace (ECMA-376 Part 3) of
/// mc:Ignorable and mc:AlternateContent, shared by every vocabulary.
// PORT: the Go variable MC (repair.go:14); use a LazyLock or thread_local if building it per call costs.
pub fn mc() -> NS {
    todo!()
}

impl Workspace {
    /// EnsureRootNamespace makes sure the root element of part declares
    /// xmlns:prefix="uri" and, when ignorable, lists prefix in mc:Ignorable
    /// (appended at the end; the attribute, and the mc declaration, made when
    /// absent), so that attributes in that namespace written anywhere in the
    /// part resolve. A root in that namespace itself is never marked
    /// ignorable: Word reads a part whose own vocabulary is ignorable as
    /// having no content it understands. It declares exactly these changes in
    /// the write set (plan.WriteSet.DeclareRootNamespace) and changes nothing
    /// when all are present. It fails, changing nothing, when the root binds
    /// prefix to another namespace. What it adds is recorded, and taken back
    /// by DropUnusedRootNamespaces once nothing in the part uses it.
    pub fn ensure_root_namespace(&self, part: &str, prefix: &str, uri: &str, ignorable: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Repair sets attribute qname of element n in part to value, declaring
    /// it as a repair (plan.WriteSet.DeclareRepair): n may be inside a unit no
    /// operation targeted. It is for identity attributes a format restores on
    /// every save (a missing, malformed or duplicate w14:paraId); the prefix
    /// of qname must be in scope at n (declare it on the root first with
    /// EnsureRootNamespace).
    pub fn repair(&self, part: &str, n: impl Into<Option<Node>>, qname: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrNotCreated is returned by SetCreatedAttr for an element the plan did
    /// not create.
    pub fn err_not_created = "edit: element was not created by this plan"
}

impl Workspace {
    /// SetCreatedAttr sets attribute qname of element n to value, for ids
    /// assigned after an element was created (a fresh w:id on a cloned
    /// revision, a w14:paraId on a copied paragraph). n must be one this
    /// workspace created (Created), which places it inside a declared target
    /// or container; it fails with ErrNotCreated otherwise.
    pub fn set_created_attr(&self, n: impl Into<Option<Node>>, qname: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
