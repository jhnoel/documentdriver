use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Format is what the core needs from a format's edit layer.
#[derive(Clone)]
pub struct Format {
    /// Vocab lists the namespace families the format writes.
    pub vocab: Vocab,
    /// Units divides the format's parts into the units the commit-time
    /// verifier compares (plan.Verify) and RawSetAttr declares.
    pub units: Rc<dyn plan::Units>,
    /// Type returns the schema complex type of a handle's branch element
    /// (p:sp is p:CT_Shape), and false when the schema does not tabulate
    /// it. Ensure and the placed inserts walk paths from it.
    pub type_: Option<Rc<dyn Fn(Node) -> Option<String>>>,
    /// Bound reports whether a path step onto element e would leave the
    /// handle's own content (into another object); such paths fail.
    pub bound: Option<Rc<dyn Fn(Node) -> bool>>,
    /// PropertyChoices are the complex types whose repeated choice holds
    /// properties that each appear once (w:CT_RPr): Ensure places a new
    /// one by declaration order instead of refusing a repeated slot.
    pub property_choices: std::collections::BTreeMap<String, bool>,
}

/// Workspace is a plan's editing view of a package, shared by the
/// formats: it records the write set (parts, target units and container
/// units, keyed by part) that Verify checks at commit, hands out Handles
/// and places units. A format's edit layer wraps it with its own
/// addresses; it never saves.
#[derive(Clone)]
pub struct Workspace {
    pub(crate) pkg: Option<Rc<opc::Package>>,
    pub(crate) ws: Rc<plan::WriteSet>,
    pub(crate) f: Rc<Format>,
    /// created holds every element the workspace inserted new, with its
    /// part key, and order the same elements in creation order (see
    /// Created).
    pub(crate) created: RefCell<std::collections::HashMap<Node, String>>,
    pub(crate) order: RefCell<Vec<Node>>,
    /// seq is each created element's position in order.
    pub(crate) seq: RefCell<std::collections::HashMap<Node, i64>>,
    /// source maps a copy to the element it was made from (SourceOf).
    pub(crate) source: RefCell<std::collections::HashMap<Node, Node>>,
    /// roots are the root declarations the plan added, by part key
    /// (roots.go).
    pub(crate) roots: RefCell<std::collections::BTreeMap<String, Rc<RootRecord>>>,
    /// replaced maps an element ReplaceWith put in to the element it took
    /// the place of (Original).
    pub(crate) replaced: RefCell<std::collections::HashMap<Node, Node>>,
    /// placed holds each element a verb moved to a new parent, with
    /// whether the plan had made it at that moment (see Made).
    pub(crate) placed: RefCell<std::collections::HashMap<Node, bool>>,
}

impl plan::Workspace for Workspace {
    fn verify(&self) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// New returns a workspace over pkg for format f.
pub fn new(pkg: &Rc<opc::Package>, f: &Format) -> Rc<Workspace> {
    todo!()
}

impl Workspace {
    /// Tree returns the parsed tree of a part of the working copy.
    pub fn tree(&self, part: &str) -> std::result::Result<Option<Document>, gostd::Error> {
        todo!()
    }

    /// DeclarePart adds a part the plan may change as a whole (relationships,
    /// content types, media). Parts with units are declared through Target
    /// and DeclareContainer instead, which also say which units may change.
    pub fn declare_part(&self, name: &str) {
        todo!()
    }

    /// DeclareSpliced declares that part may change by a splice patch within
    /// spans of its original bytes (plan.WriteSet.DeclareSpliced): the xlsx
    /// edit layer's worksheets, which are never parsed into a tree.
    pub fn declare_spliced(&self, part: &str, spans: &[ooxml_splice::Span]) {
        todo!()
    }

    /// DeclareContainer declares unit n of part as a container of the plan:
    /// its list of child units may change.
    pub fn declare_container(&self, part: &str, n: Node) {
        todo!()
    }

    /// Target returns a Handle over the branch elements br of one addressed
    /// thing in part (br[0] is the one the views show) and declares each as a
    /// target of the plan: its own content may change. label names it in
    /// errors.
    pub fn target(self: &Rc<Self>, part: &str, label: &str, br: &[Node]) -> Rc<Handle> {
        todo!()
    }

    /// Peek returns a Handle over br for reading only: it declares nothing,
    /// so any change made through it fails Verify.
    pub fn peek(self: &Rc<Self>, part: &str, label: &str, br: &[Node]) -> Rc<Handle> {
        todo!()
    }

    /// Verify checks the working copy against the write set before commit
    /// (plan.Verify over the format's units).
    pub fn verify(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RawSetAttr sets an attribute on every element a selector matches in one
    /// part (see tree.Document.Select). It backs debug commands and is
    /// explicitly unsafe: it bypasses the property codecs and mc branches. It
    /// still declares its write set exactly: the part, and in a part with
    /// units the nearest enclosing unit of each matched element (or the root
    /// element), so the verifier holds it to the elements it matched. It
    /// returns the number of elements changed.
    pub fn raw_set_attr(&self, part: &str, selector: &str, attr: &str, value: &str) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }

    /// enclosingUnit returns the nearest ancestor-or-self of e that the
    /// verifier compares on its own, or the root element.
    pub(crate) fn enclosing_unit(&self, doc: Document, e: Node) -> Option<Node> {
        todo!()
    }

    /// Declared returns the plan's write set for reading (integrity
    /// attribution: which parts, units and attributes the plan declared).
    /// Declarations go through the workspace, its handles and regions only.
    pub fn declared(&self) -> Declared {
        todo!()
    }
}

/// Declared is a read-only view of a plan's write set.
#[derive(Clone)]
pub struct Declared {
    pub(crate) ws: Rc<plan::WriteSet>,
}

impl Declared {
    /// Parts returns the declared part keys, sorted.
    pub fn parts(&self) -> Vec<String> {
        todo!()
    }

    /// Targets returns the declared target units of part.
    pub fn targets(&self, part: &str) -> Vec<Node> {
        todo!()
    }

    /// Containers returns the declared container units of part.
    pub fn containers(&self, part: &str) -> Vec<Node> {
        todo!()
    }

    /// Repairs returns the declared repaired attributes of part.
    pub fn repairs(&self, part: &str) -> Vec<plan::RepairedAttr> {
        todo!()
    }

    /// RootNamespaces returns the declared root namespaces of part.
    pub fn root_namespaces(&self, part: &str) -> std::collections::BTreeMap<String, plan::RootNamespace> {
        todo!()
    }
}
