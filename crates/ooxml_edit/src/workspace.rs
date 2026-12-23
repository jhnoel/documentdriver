use crate::*;
use gostd::strconv::quote;
use gostd::{Result, errorf};
use ooxml_tree::{Document, Node};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

/// The complex type a format gives an element, None when the schema does
/// not tabulate it.
pub type TypeFn = Rc<dyn Fn(Node) -> Option<Cow<'static, str>>>;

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
    pub type_: Option<TypeFn>,
    /// Bound reports whether a path step onto element e would leave the
    /// handle's own content (into another object); such paths fail.
    pub bound: Option<Rc<dyn Fn(Node) -> bool>>,
    /// PropertyChoices are the complex types whose repeated choice holds
    /// properties that each appear once (w:CT_RPr): Ensure places a new
    /// one by declaration order instead of refusing a repeated slot.
    pub property_choices: BTreeMap<String, bool>,
}

/// NodeHasher hashes a node by its address: the lookups walk ancestor
/// chains, and an address is not under a document's control.
#[derive(Copy, Clone, Default)]
pub(crate) struct NodeHasher(u64);

impl Hasher for NodeHasher {
    fn finish(&self) -> u64 {
        self.0.rotate_left(32)
    }
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.write_u64(u64::from(x));
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0 ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
}

/// A map keyed by node identity.
pub(crate) type NodeMap<V> = HashMap<Node, V, BuildHasherDefault<NodeHasher>>;
/// A set of nodes.
pub(crate) type NodeSet = HashSet<Node, BuildHasherDefault<NodeHasher>>;

/// Workspace is a plan's editing view of a package, shared by the
/// formats: it records the write set (parts, target units and container
/// units, keyed by part) that Verify checks at commit, hands out Handles
/// and places units. A format's edit layer wraps it with its own
/// addresses; it never saves.
pub struct Workspace {
    pub(crate) pkg: Option<Rc<opc::Package>>,
    pub(crate) ws: Rc<plan::WriteSet>,
    pub(crate) f: Format,
    /// created holds every element the workspace inserted new, with its
    /// part key and its position among them in creation order, and order
    /// the elements recorded in each part, by part key (see Created). moved
    /// reports that one was recorded in a second part: it is then in the
    /// order of both, and not at its place.
    pub(crate) created: RefCell<NodeMap<CreatedRec>>,
    pub(crate) order: RefCell<BTreeMap<Rc<str>, Vec<Node>>>,
    pub(crate) moved: Cell<bool>,
    /// source maps a copy to the element it was made from (SourceOf).
    pub(crate) source: RefCell<NodeMap<Node>>,
    /// roots are the root declarations the plan added, by part key
    /// (roots.go).
    pub(crate) roots: RefCell<BTreeMap<String, Rc<RootRecord>>>,
    /// replaced maps an element ReplaceWith put in to the element it took
    /// the place of (Original).
    pub(crate) replaced: RefCell<NodeMap<Node>>,
    /// placed holds each element a verb moved to a new parent, with
    /// whether the plan had made it at that moment (see Made).
    pub(crate) placed: RefCell<NodeMap<bool>>,
    /// whole holds the units declared with every unit inside them while
    /// nothing in them had changed (declare_all).
    pub(crate) whole: RefCell<HashSet<Node, BuildHasherDefault<NodeHasher>>>,
    /// originals holds the copies original has parsed, by the element they
    /// are the input form of: a tree stays for the life of the process, so
    /// asking again must not make another.
    pub(crate) originals: RefCell<NodeMap<Node>>,
}

impl plan::Workspace for Workspace {
    /// Verify checks the working copy against the write set before commit
    /// (plan.Verify over the format's units).
    fn verify(&self) -> Result<()> {
        Workspace::verify(self)
    }
}

/// New returns a workspace over pkg for format f.
pub fn new(pkg: &Rc<opc::Package>, f: &Format) -> Rc<Workspace> {
    Rc::new(Workspace::over(Some(pkg.clone()), f))
}

impl Workspace {
    /// over returns an empty workspace over pkg, None for a private copy.
    pub(crate) fn over(pkg: Option<Rc<opc::Package>>, f: &Format) -> Workspace {
        Workspace {
            pkg,
            ws: plan::new_write_set(),
            f: f.clone(),
            created: RefCell::default(),
            order: RefCell::default(),
            moved: Cell::default(),
            source: RefCell::default(),
            roots: RefCell::default(),
            replaced: RefCell::default(),
            placed: RefCell::default(),
            whole: RefCell::default(),
            originals: RefCell::default(),
        }
    }

    /// package returns the working copy, failing for a private copy.
    fn package(&self) -> Result<&Rc<opc::Package>> {
        self.pkg
            .as_ref()
            .ok_or_else(|| errorf!("edit: a private copy has no package"))
    }

    /// Tree returns the parsed tree of a part of the working copy.
    pub fn tree(&self, part: &str) -> Result<Document> {
        self.package()?.part(part)?.tree()
    }

    /// DeclarePart adds a part the plan may change as a whole (relationships,
    /// content types, media). Parts with units are declared through Target
    /// and DeclareContainer instead, which also say which units may change.
    pub fn declare_part(&self, name: &str) {
        self.ws.declare_part(name);
    }

    /// DeclareSpliced declares that part may change by a splice patch within
    /// spans of its original bytes (plan.WriteSet.DeclareSpliced): the xlsx
    /// edit layer's worksheets, which are never parsed into a tree.
    pub fn declare_spliced(&self, part: &str, spans: &[ooxml_splice::Span]) {
        self.ws.declare_spliced(part, spans);
    }

    /// DeclareContainer declares unit n of part as a container of the plan:
    /// its list of child units may change.
    pub fn declare_container(&self, part: &str, n: Node) {
        self.ws.declare_container(part, n);
    }

    /// Target returns a Handle over the branch elements br of one addressed
    /// thing in part (br[0] is the one the views show) and declares each as a
    /// target of the plan: its own content may change. label names it in
    /// errors.
    pub fn target(self: &Rc<Self>, part: &str, label: &str, br: &[Node]) -> Rc<Handle> {
        for &b in br {
            self.ws.declare_target(part, b);
        }
        self.peek(part, label, br)
    }

    /// Peek returns a Handle over br for reading only: it declares nothing,
    /// so any change made through it fails Verify.
    pub fn peek(self: &Rc<Self>, part: &str, label: &str, br: &[Node]) -> Rc<Handle> {
        self.handle(part, label, br, None)
    }

    /// handle returns a Handle over br, a region when reg is set.
    pub(crate) fn handle(
        self: &Rc<Self>,
        part: &str,
        label: &str,
        br: &[Node],
        reg: Option<Region>,
    ) -> Rc<Handle> {
        Rc::new(Handle {
            w: self.clone(),
            part: part.to_string(),
            label: label.to_string(),
            br: br.to_vec(),
            reg: reg.map(Rc::new),
        })
    }

    pub fn verify(&self) -> Result<()> {
        plan::verify(self.package()?, &self.ws, &*self.f.units)
    }

    /// RawSetAttr sets an attribute on every element a selector matches in one
    /// part (see tree.Document.Select). It backs debug commands and is
    /// explicitly unsafe: it bypasses the property codecs and mc branches. It
    /// still declares its write set exactly: the part, and in a part with
    /// units the nearest enclosing unit of each matched element (or the root
    /// element), so the verifier holds it to the elements it matched. It
    /// returns the number of elements changed.
    pub fn raw_set_attr(&self, part: &str, selector: &str, attr: &str, value: &str) -> Result<i64> {
        let doc = self.tree(part)?;
        let nodes = doc.select(selector)?;
        if nodes.is_empty() {
            return Err(errorf!(
                "selector {} matched nothing in {part}",
                quote(selector)
            ));
        }
        self.declare_part(part);
        for &el in &nodes {
            if let Some(u) = self.enclosing_unit(doc, el) {
                self.ws.declare_target(part, u);
            }
        }
        for el in &nodes {
            el.set_attr(attr, value)?;
        }
        Ok(nodes.len() as i64)
    }

    /// enclosingUnit returns the nearest ancestor-or-self of e that the
    /// verifier compares on its own, or the root element.
    pub(crate) fn enclosing_unit(&self, doc: Document, e: Node) -> Option<Node> {
        let root = doc.root();
        ancestors(e)
            .find(|&p| Some(p) == root || self.is_unit(p))
            .or(root)
    }

    /// is_unit reports whether the format's verifier compares e on its own.
    pub(crate) fn is_unit(&self, e: Node) -> bool {
        self.f.units.is_unit(e)
    }

    /// bounds reports whether the format bounds e: a path step onto it
    /// leaves the handle's own content.
    pub(crate) fn bounds(&self, e: Node) -> bool {
        self.f.bound.as_ref().is_some_and(|bound| bound(e))
    }

    /// Declared returns the plan's write set for reading (integrity
    /// attribution: which parts, units and attributes the plan declared).
    /// Declarations go through the workspace, its handles and regions only.
    pub fn declared(&self) -> Declared {
        Declared {
            ws: self.ws.clone(),
        }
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
        self.ws.parts()
    }

    /// UnitsFrom returns the declared target and container units of part,
    /// each once, in the order they were declared, without the first i.
    pub fn units_from(&self, part: &str, i: usize) -> Vec<Node> {
        self.ws.units_from(part, i)
    }

    /// Targets returns the declared target units of part.
    pub fn targets(&self, part: &str) -> Vec<Node> {
        self.ws.targets(part)
    }

    /// Containers returns the declared container units of part.
    pub fn containers(&self, part: &str) -> Vec<Node> {
        self.ws.containers(part)
    }

    /// Repairs returns the declared repaired attributes of part.
    pub fn repairs(&self, part: &str) -> Vec<plan::RepairedAttr> {
        self.ws.repairs(part)
    }

    /// RootNamespaces returns the declared root namespaces of part.
    pub fn root_namespaces(&self, part: &str) -> BTreeMap<String, plan::RootNamespace> {
        self.ws.root_namespaces(part)
    }
}
