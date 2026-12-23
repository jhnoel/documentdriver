use ooxml_splice::Span;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// Attribute names of elements, sorted. A plan can declare one for every
/// paragraph of a document, so they are kept small.
type NodeAttrs = HashMap<Node, Vec<&'static str>>;

/// Declared elements, by part key.
pub(crate) type NodeSets = BTreeMap<String, HashMap<Node, bool>>;

/// WriteSet is what a plan's operations declared they may change. A
/// format's edit layer declares into it as it hands out targets; Verify
/// holds the working copy to it at commit.
///
/// Five kinds of declaration: a part may change as a whole (relationships,
/// content types, media, or a part without units); a target unit may
/// change its own content (an object, every branch); a container unit may
/// change its list of child units (a shape tree, a group, a branch); the
/// part's root element may gain namespace declarations, and prefixes at
/// the end of its mc:Ignorable list (DeclareRootNamespace); an element
/// anywhere in the part may gain, or have rewritten, one identity
/// attribute (DeclareRepair: a repaired w14:paraId). Which elements are
/// units is the format's (Units).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WriteSet {
    /// parts are the declared parts, by part key.
    pub(crate) parts: RefCell<BTreeMap<String, bool>>,
    /// targets and containers are declared unit elements, by part key.
    pub(crate) targets: RefCell<NodeSets>,
    pub(crate) containers: RefCell<NodeSets>,
    /// units are both, each once, in the order they were declared.
    pub(crate) units: RefCell<BTreeMap<String, Vec<Node>>>,
    /// roots are the declared root namespaces, by part key and prefix.
    pub(crate) roots: RefCell<BTreeMap<String, BTreeMap<String, RootNamespace>>>,
    /// repairs are the declared repaired attributes, by part key, element
    /// and qualified name.
    pub(crate) repairs: RefCell<BTreeMap<String, NodeAttrs>>,
    /// spliced are the declared spans of spliced parts, by part key.
    pub(crate) spliced: RefCell<BTreeMap<String, Vec<Span>>>,
}

/// RootNamespace is a namespace declaration a plan may add on a part's
/// root element: xmlns:Prefix="URI", and, when Ignorable, Prefix appended
/// to the root's mc:Ignorable list (made when absent).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RootNamespace {
    pub uri: String,
    pub ignorable: bool,
}

/// NewWriteSet returns an empty write set.
pub fn new_write_set() -> Rc<WriteSet> {
    Rc::new(WriteSet::default())
}

/// PartKey returns the key a part name is declared under: with a leading
/// slash, lower case (part names compare case-insensitively).
pub fn part_key(name: &str) -> String {
    opc::part_key(name)
}

impl WriteSet {
    /// DeclarePart declares a part the plan may change as a whole.
    pub fn declare_part(&self, name: &str) {
        self.parts.borrow_mut().insert(part_key(name), true);
    }

    /// DeclareTarget declares unit n of part as a target: its own content may
    /// change, and it may be removed. It declares the part too.
    pub fn declare_target(&self, part: &str, n: Node) {
        self.add(&self.targets, part, n);
    }

    /// DeclareContainer declares unit n of part as a container: its list of
    /// child units may change. It declares the part too.
    pub fn declare_container(&self, part: &str, n: Node) {
        self.add(&self.containers, part, n);
    }

    /// declare_units declares each of nodes, of part, as both a target and a
    /// container.
    pub fn declare_units(&self, part: &str, nodes: &[Node]) {
        if nodes.is_empty() {
            return;
        }
        let k = part_key(part);
        self.note_units(&k, nodes);
        for m in [&self.targets, &self.containers] {
            m.borrow_mut()
                .entry(k.clone())
                .or_default()
                .extend(nodes.iter().map(|&n| (n, true)));
        }
        self.parts.borrow_mut().insert(k, true);
    }

    /// add declares part and records node n in the given target or container map.
    pub(crate) fn add(&self, m: &RefCell<NodeSets>, part: &str, n: Node) {
        let k = part_key(part);
        self.note_units(&k, &[n]);
        m.borrow_mut().entry(k.clone()).or_default().insert(n, true);
        self.parts.borrow_mut().insert(k, true);
    }

    /// note_units adds the nodes of part key k that are not declared yet to
    /// the units, before they are. A node is in nodes once.
    fn note_units(&self, k: &str, nodes: &[Node]) {
        let (targets, containers) = (self.targets.borrow(), self.containers.borrow());
        let declared = [targets.get(k), containers.get(k)];
        let mut units = self.units.borrow_mut();
        let units = units.entry(k.to_string()).or_default();
        units.extend(
            nodes
                .iter()
                .filter(|n| !declared.iter().flatten().any(|m| m.contains_key(n))),
        );
    }

    /// UnitsFrom returns the declared target and container units of part,
    /// each once, in the order they were declared, without the first i. A
    /// caller that has read i of them reads what was declared since.
    pub fn units_from(&self, part: &str, i: usize) -> Vec<Node> {
        self.units
            .borrow()
            .get(&part_key(part))
            .map(|u| u[i..].to_vec())
            .unwrap_or_default()
    }

    /// DeclareRootNamespace declares that the root element of part may gain
    /// the declaration xmlns:prefix="uri" and, when ignorable, prefix at the
    /// end of its mc:Ignorable list (the attribute made when absent, which
    /// needs mc declared too: declare it as well). Nothing else of the root's
    /// start tag may change through this declaration; Verify checks that an
    /// existing declaration of prefix keeps its value, that a new one names
    /// uri, and that the list only grew at its end by declared prefixes. It
    /// declares the part too.
    pub fn declare_root_namespace(&self, part: &str, prefix: &str, uri: &str, ignorable: bool) {
        let k = part_key(part);
        self.parts.borrow_mut().insert(k.clone(), true);
        let mut roots = self.roots.borrow_mut();
        let d = roots
            .entry(k)
            .or_default()
            .entry(prefix.to_string())
            .or_default();
        d.uri = uri.to_string();
        d.ignorable = d.ignorable || ignorable;
    }

    /// DeclareRepair declares that element n of part may gain the attribute
    /// qname, or have its value rewritten: the repair of an identity
    /// attribute (a missing, malformed or duplicate w14:paraId) that a format
    /// makes on any save, whether or not an operation targeted n. The
    /// attribute may not be removed, and nothing else of n changes through
    /// this declaration. It declares the part too.
    pub fn declare_repair(&self, part: &str, n: Node, qname: &str) {
        let k = part_key(part);
        self.parts.borrow_mut().insert(k.clone(), true);
        let mut repairs = self.repairs.borrow_mut();
        let names = repairs
            .entry(k)
            .or_default()
            .entry(n)
            .or_insert_with(|| Vec::with_capacity(1));
        if let Err(at) = names.binary_search(&qname) {
            names.insert(at, ooxml_tree::intern(qname));
        }
    }

    /// DeclareSpliced declares that part may change by a splice patch
    /// (opc.Part.SetPatch) within spans of its original bytes, and nowhere
    /// else. Verify checks such a part with no tree: every replacement of its
    /// patch must lie inside the declared spans (an insertion point inside
    /// or at either end of one), and the part must have changed by its patch
    /// alone. Calls add spans. It declares the part too.
    pub fn declare_spliced(&self, part: &str, spans: &[Span]) {
        let k = part_key(part);
        self.parts.borrow_mut().insert(k.clone(), true);
        self.spliced
            .borrow_mut()
            .entry(k)
            .or_default()
            .extend_from_slice(spans);
    }
}

/// RepairedAttr is one declared repair: attribute QName of Node.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RepairedAttr {
    pub node: Node,
    pub q_name: String,
}

/// byOffset sorts nodes by their original byte offset, nodes built since
/// last, so listings are deterministic.
pub(crate) fn by_offset(nodes: impl Iterator<Item = Node>) -> Vec<Node> {
    let mut out: Vec<(i64, Node)> = nodes
        .map(|n| (n.span().map_or(i64::MAX, |s| s.0), n))
        .collect();
    out.sort_by_key(|(at, _)| *at);
    out.into_iter().map(|(_, n)| n).collect()
}

impl WriteSet {
    /// Parts returns the declared part keys, sorted.
    pub fn parts(&self) -> Vec<String> {
        self.parts.borrow().keys().cloned().collect()
    }

    /// Targets returns the declared target units of part, in original byte
    /// order.
    pub fn targets(&self, part: &str) -> Vec<Node> {
        self.targets
            .borrow()
            .get(&part_key(part))
            .map_or_else(Vec::new, |m| by_offset(m.keys().copied()))
    }

    /// Containers returns the declared container units of part, in original
    /// byte order.
    pub fn containers(&self, part: &str) -> Vec<Node> {
        self.containers
            .borrow()
            .get(&part_key(part))
            .map_or_else(Vec::new, |m| by_offset(m.keys().copied()))
    }

    /// Repairs returns the declared repaired attributes of part, in original
    /// byte order of their elements, then by name.
    pub fn repairs(&self, part: &str) -> Vec<RepairedAttr> {
        let repairs = self.repairs.borrow();
        let Some(m) = repairs.get(&part_key(part)) else {
            return Vec::new();
        };
        by_offset(m.keys().copied())
            .into_iter()
            .flat_map(|n| {
                m[&n].iter().map(move |q| RepairedAttr {
                    node: n,
                    q_name: q.to_string(),
                })
            })
            .collect()
    }

    /// RootNamespaces returns the root namespace declarations of part, by
    /// prefix.
    pub fn root_namespaces(&self, part: &str) -> BTreeMap<String, RootNamespace> {
        self.roots
            .borrow()
            .get(&part_key(part))
            .cloned()
            .unwrap_or_default()
    }
}
