use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ErrBranch is returned when an edit cannot be applied to every
/// mc:AlternateContent branch of an object: the design requires the same
/// change in every branch, or none (core.ErrBranch).
// PORT: the Go variable ErrBranch (handle.go:16); use a LazyLock or thread_local if building it per call costs.
pub fn err_branch() -> gostd::Error {
    todo!()
}

/// Name is an element name: a namespace family (transitional and strict
/// URIs), the prefix to use if no prefix for it is in scope, and the local
/// name (core.Name).
pub type Name = ooxml_edit::Name;

/// Path is a sequence of child element names from an object's element
/// (core.Path).
pub type Path = ooxml_edit::Path;

/// AttrEdit is one attribute change (core.AttrEdit).
pub type AttrEdit = ooxml_edit::AttrEdit;

/// The namespace families the pptx edit layer writes, with the schema
/// tables that place their elements.
// PORT: the Go variable pmlNS (handle.go:33); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn pml_ns() -> ooxml_edit::NS {
    todo!()
}

// PORT: the Go variable dmlNS (handle.go:34); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn dml_ns() -> ooxml_edit::NS {
    todo!()
}

// PORT: the Go variable vocab (handle.go:35); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn vocab() -> ooxml_edit::Vocab {
    todo!()
}

/// P returns a PresentationML element name.
pub fn p(local: impl Into<std::borrow::Cow<'static, str>>) -> ooxml_edit::Name {
    todo!()
}

/// A returns a DrawingML element name.
pub fn a(local: impl Into<std::borrow::Cow<'static, str>>) -> ooxml_edit::Name {
    todo!()
}

/// Q returns an element name in a single namespace uri.
pub fn q(uri: &'static str, prefix: &'static str, local: impl Into<std::borrow::Cow<'static, str>>) -> ooxml_edit::Name {
    todo!()
}

/// Handle is a write handle on one object: every mc:AlternateContent
/// branch element of one address. It is the core's Handle (whose methods
/// are the only mutators operation code uses; each applies to every branch
/// or fails) with the object's address and the slide-specific reads and
/// writes. A Handle is obtained only from Workspace.Target, which declares
/// the object in the write set, or Peek, which declares nothing.
#[derive(Clone)]
pub struct Handle {
    pub handle: Rc<ooxml_edit::Handle>,
    pub(crate) w: Rc<Workspace>,
    pub(crate) ref_: Ref,
    /// cell is set on a table cell's handle (Workspace.TableCell): its
    /// elements are the cell's a:txBody in every branch.
    pub(crate) cell: bool,
}

impl ooxml_edit::Branched for Handle {
    fn branches(&self) -> i64 {
        todo!() // PORT: call the method of the same name
    }
}

impl Handle {
    /// TextBody returns branch i's text body for reading: the object's
    /// p:txBody, or on a table cell's handle the cell's a:txBody; nil when
    /// there is none.
    pub fn text_body(&self, i: i64) -> Option<Node> {
        todo!()
    }

    /// OriginalTextBody returns branch i's text body as the input held it
    /// (core Handle.OriginalBranch), detached, for reading; nil when the input had
    /// none: the object, or its text body, is the plan's.
    pub fn original_text_body(&self, i: i64) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!()
    }

    /// bodyPath is the path from the handle's element to its text body.
    pub(crate) fn body_path(&self) -> ooxml_edit::Path {
        todo!()
    }

    /// Ref returns the handle's address.
    pub fn ref_(&self) -> Ref {
        todo!()
    }

    /// Kind returns the local name of the projected element (sp, cxnSp, grpSp,
    /// pic, graphicFrame, contentPart).
    pub fn kind(&self) -> String {
        todo!()
    }
}

impl Workspace {
    /// Target resolves ref to a Handle and declares the object, in every
    /// branch, as a target of the plan: its own content may change.
    pub fn target(self: &Rc<Self>, ref_: &Ref) -> std::result::Result<Rc<Handle>, gostd::Error> {
        todo!()
    }

    /// SlideContainer declares a slide's shape tree as a container of the
    /// plan: objects may be added to it, removed from it or reordered in it.
    pub fn slide_container(&self, part: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Container declares the group at ref (every branch) as a container of
    /// the plan: its child objects may be added, removed or reordered.
    pub fn container(&self, ref_: &Ref) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// enclosingBranch returns the nearest mc:Choice or mc:Fallback around e
/// that belongs to an object-level mc:AlternateContent, and that element.
pub(crate) fn enclosing_branch(e: Node) -> (Option<Node>, Option<Node>) {
    todo!()
}

/// isBranch reports whether e is an mc:Choice or mc:Fallback element.
pub(crate) fn is_branch(e: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// branchObjects lists the objects in a branch subtree in document order,
/// groups included.
pub(crate) fn branch_objects(branch: Node) -> Vec<Node> {
    todo!()
}

/// counterparts returns e followed by the matching object in every other
/// branch of the mc:AlternateContent around it: the object with the same
/// cNvPr id and the same ordinal among that id within its branch. An
/// object outside mc:AlternateContent is its own only branch.
pub(crate) fn counterparts(e: Node) -> std::result::Result<Vec<Node>, gostd::Error> {
    todo!()
}

impl Handle {
    /// ParentMap returns the map from branch i's parent coordinate space (its
    /// enclosing group's child space, or the slide) to slide space.
    pub fn parent_map(&self, i: i64) -> std::result::Result<pptx_derive::Parent, gostd::Error> {
        todo!()
    }

    /// Chain returns branch i's inheritance chain: the object itself, then its
    /// matching layout and master placeholders, as the read model builds it.
    pub fn chain(&self, i: i64) -> std::result::Result<Vec<pptx_derive::Link>, gostd::Error> {
        todo!()
    }
}

impl Workspace {
    /// layoutTrees returns the shape trees of a slide's layout and master, nil
    /// where there is none.
    pub(crate) fn layout_trees(&self, part: &str) -> std::result::Result<(Option<Node>, Option<Node>), gostd::Error> {
        todo!()
    }

    /// related loads the part related to src by the first relationship of type
    /// want (a ctypes.Rel constant, either vocabulary).
    pub(crate) fn related(&self, src: &str, want: &str) -> std::result::Result<(String, Option<Document>), gostd::Error> {
        todo!()
    }
}

/// kindNames are the object kinds by element name, as an agent knows
/// them from read (a graphic frame and a content part read as other).
pub(crate) static KIND_NAMES: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("contentPart", "content part"),
    ("cxnSp", "connector"),
    ("graphicFrame", "graphic frame"),
    ("grpSp", "group"),
    ("pic", "picture"),
    ("sp", "shape"),
]));

/// KindName returns the kind of an object element (local name sp,
/// cxnSp, ...) in a message's plan terms: shape, connector, group,
/// picture, graphic frame or content part; another name as it is.
pub fn kind_name(local: &str) -> String {
    todo!()
}
