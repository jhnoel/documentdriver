use crate::*;
use gostd::strconv::atoi;
use gostd::{Error, ErrorValue, Result, path};
use ooxml_tree::{Document, Kind, Node};
use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Deref;
use std::rc::Rc;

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
        self.target_mode == "External"
    }
}

/// Rels is the relationships part of one source part, edited through its
/// tree. A source without a relationships part has an empty Rels; the part is
/// created on the first Add.
///
/// It keeps its package open. The package keeps only the state every Rels of
/// one source shares, never a Rels: that would be a cycle, and neither
/// would be freed.
pub struct Rels {
    pub(crate) pkg: Rc<Package>,
    state: Rc<RelsState>,
}

impl Deref for Rels {
    type Target = RelsState;
    fn deref(&self) -> &RelsState {
        &self.state
    }
}

/// RelsState is what the values of [`Rels`] for one source share.
pub struct RelsState {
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
    pub(crate) by_id: RefCell<Option<HashMap<Cow<'static, str>, Node>>>,
    /// avoid are the ids NextID passes over, once read (free), and removed
    /// the ids Remove took out, which it does not pass over.
    pub(crate) avoid: OnceCell<HashSet<String>>,
    pub(crate) removed: RefCell<HashSet<String>>,
    /// links indexes the external hyperlinks by target, for HyperlinkTo.
    links: RefCell<LinkIndex>,
}

/// linkIndex holds the id of the first external hyperlink relationship to
/// each target among the relationships up to element last.
#[derive(Default)]
struct LinkIndex {
    ids: HashMap<String, String>,
    last: Option<Node>,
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
    let mut next = e.next_sibling();
    while let Some(s) = next {
        if s.kind() == Kind::ElementNode {
            return false;
        }
        next = s.next_sibling();
    }
    true
}

/// RelsName returns the relationships part name for a source part ("/" for
/// the package itself).
pub fn rels_name(source: &str) -> String {
    if source == "/" || source.is_empty() {
        return PACKAGE_RELS_NAME.to_string();
    }
    let (dir, file) = path::split(source);
    format!("{dir}_rels/{file}.rels")
}

/// The namespace of a relationships part.
const NS_RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// checked_root returns a relationships part's document, or a *PartError
/// with a *RelsRootError when its root is not Relationships of NS_RELS: it
/// states no relationships then, and cannot be read as if it did.
fn checked_root(name: &str, doc: Document) -> Result<Document> {
    if doc.root().is_some_and(|r| r.is(NS_RELS, "Relationships")) {
        return Ok(doc);
    }
    let root = doc.root().map_or("(none)".into(), |r| r.name().to_string());
    Err(Error::of(PartError {
        name: name.into(),
        err: Error::of(RelsRootError { root }),
    }))
}

impl Package {
    /// Rels returns the relationships of source ("/" for the package). A
    /// relationships part that cannot be read, or whose root is not
    /// Relationships, is a *PartError.
    pub fn rels(&self, source: &str) -> Result<Rc<Rels>> {
        let source = rooted(source);
        let key = part_key(&source);
        if let Some(r) = self.rels.borrow().get(&key) {
            return Ok(Rc::new(Rels {
                pkg: self.rc(),
                state: r.clone(),
            }));
        }
        let name = rels_name(&source);
        let doc = match self.member(&name).filter(|m| !m.deleted.get()) {
            Some(m) => Some(checked_root(&m.name, m.tree()?)?),
            None => None,
        };
        let state = Rc::new(RelsState {
            source: source.into_owned(),
            name,
            doc: Cell::new(doc),
            next: Cell::default(),
            by_id: RefCell::default(),
            avoid: OnceCell::new(),
            removed: RefCell::default(),
            links: RefCell::default(),
        });
        self.rels.borrow_mut().insert(key, state.clone());
        Ok(Rc::new(Rels {
            pkg: self.rc(),
            state,
        }))
    }
}

impl Rels {
    /// Name returns the relationships part name.
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// elements walks the Relationship elements of the relationships
    /// document, none without one.
    pub(crate) fn elements(&self) -> impl Iterator<Item = Node> + use<> {
        let root = self.doc.get().and_then(|d| d.root());
        root.into_iter().flat_map(|root| {
            let ns = root.space();
            root.elements_seq()
                .filter(move |e| e.is(ns, "Relationship"))
        })
    }
}

/// relOf converts a Relationship element into its Relationship value.
pub(crate) fn rel_of(e: Node) -> Relationship {
    let attr = |name| e.attr(name).unwrap_or_default().into_owned();
    Relationship {
        id: attr("Id"),
        type_: attr("Type"),
        target: attr("Target"),
        target_mode: attr("TargetMode"),
    }
}

impl Rels {
    /// All returns the relationships in document order.
    pub fn all(&self) -> Vec<Relationship> {
        self.elements().map(rel_of).collect()
    }

    /// Get returns the relationship with the given id.
    pub fn get(&self, id: &str) -> Option<Relationship> {
        self.lookup(id).map(rel_of)
    }

    /// lookup returns the first Relationship element with the given id, or
    /// nil. It answers from the id index when the indexed element is still a
    /// child of the root with that id, or when the part is as parsed, which it
    /// was when the index was built then, and otherwise rebuilds the index, so
    /// n lookups on an unchanged part cost one scan instead of n, whether they
    /// find their id or not.
    pub(crate) fn lookup(&self, id: &str) -> Option<Node> {
        let doc = self.doc.get()?;
        let root = doc.root();
        let (built, known) = match &*self.by_id.borrow() {
            Some(by_id) => (true, by_id.get(id).copied()),
            None => (false, None),
        };
        if let Some(e) =
            known.filter(|e| e.parent() == root && e.attr("Id").unwrap_or_default() == id)
        {
            return Some(e);
        }
        if built && !doc.modified() {
            return None; // no edit since the index was built: the id is not there
        }
        let mut by_id = HashMap::new();
        for e in self.elements() {
            by_id.entry(e.attr("Id").unwrap_or_default()).or_insert(e);
        }
        let found = by_id.get(id).copied();
        *self.by_id.borrow_mut() = Some(by_id);
        found
    }

    /// HyperlinkTo returns the id of the first external hyperlink
    /// relationship to target, or None when there is none. Its index grows by
    /// the relationships added since the last call; Remove and SetTarget drop
    /// it.
    pub fn hyperlink_to(&self, target: &str) -> Option<String> {
        let root = self.doc.get()?.root()?;
        let mut links = self.links.borrow_mut();
        let known = links.last.filter(|l| l.parent() == Some(root));
        let next = match known {
            Some(last) => last.next_sibling(),
            None => {
                *links = LinkIndex::default();
                root.first_element()
            }
        };
        for e in std::iter::successors(next, |e| e.next_sibling()) {
            if !e.is(root.space(), "Relationship") {
                continue;
            }
            links.last = Some(e);
            let rel = rel_of(e);
            if ooxml_ctypes::is(&rel.type_, ooxml_ctypes::REL_HYPERLINK) && rel.external() {
                links.ids.entry(rel.target).or_insert(rel.id);
            }
        }
        links.ids.get(target).cloned()
    }

    /// ByType returns the relationships of the given type.
    pub fn by_type(&self, rel_type: &str) -> Vec<Relationship> {
        self.elements()
            .filter(|e| e.attr("Type").unwrap_or_default() == rel_type)
            .map(rel_of)
            .collect()
    }

    /// TargetPart resolves an internal relationship's target to a part name.
    pub fn target_part(&self, rel: &Relationship) -> Result<String> {
        resolve_target(&self.source, rel)
    }

    /// free returns the id rIdN of the first N from n on that the source does
    /// not name without having it (dangling).
    fn free(&self, mut n: i64) -> String {
        let avoid = self.avoid.get_or_init(|| self.dangling());
        loop {
            let id = format!("rId{n}");
            if !avoid.contains(&id) {
                return id;
            }
            n = n.wrapping_add(1);
        }
    }

    /// NextID returns the next free id of the form rIdN: one more than the
    /// largest N in use, so an id is never reused within a part, passing over
    /// the ids the source names without having them: its content would then
    /// use the new relationship.
    pub fn next_id(&self) -> String {
        if let (
            Some(doc),
            NextID {
                id,
                last: Some(last),
            },
        ) = (self.doc.get(), self.next.get())
            && id > 0
            && last.parent() == doc.root()
            && last_element(last)
        {
            return self.free(id);
        }
        let number = |e: Node| atoi(e.attr("Id")?.strip_prefix("rId")?).ok();
        let highest = self.elements().filter_map(number).fold(0, i64::max);
        self.free(highest.wrapping_add(1))
    }

    /// Add appends a relationship with the next free id and returns the id. An
    /// external target gets TargetMode="External".
    pub fn add(&self, rel_type: &str, target: &str, external: bool) -> Result<String> {
        let doc = match self.doc.get() {
            Some(doc) => doc,
            None => self.create()?,
        };
        let Some(root) = doc.root() else {
            gostd::bail!("opc: {} has no root element", self.name); // the parser makes none
        };
        let id = self.next_id();
        let el = ooxml_tree::new_element(root.space(), root.prefix(), "Relationship")?;
        el.set_attr("Id", &id)?;
        el.set_attr("Type", rel_type)?;
        el.set_attr("Target", target)?;
        if external {
            el.set_attr("TargetMode", "External")?;
        }
        let ns = root.space();
        insert_after_last(root, el, &mut |e| e.is(ns, "Relationship"))?;
        // The next id is one past this one when this one was the highest (it
        // was: NextID gave it), so Add after Add need not rescan.
        if let Some(n) = id.strip_prefix("rId").and_then(|n| atoi(n).ok()) {
            self.next.set(NextID {
                id: n.wrapping_add(1),
                last: Some(el),
            });
        }
        Ok(id)
    }

    /// Remove deletes the relationship with the given id. It reports whether it
    /// existed.
    pub fn remove(&self, id: &str) -> bool {
        *self.links.borrow_mut() = LinkIndex::default();
        self.pkg.name_gone();
        let gone = self.lookup(id).is_some_and(|e| e.remove().is_ok());
        if gone {
            self.removed.borrow_mut().insert(id.to_string());
        }
        gone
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
    pub fn set_target(&self, id: &str, target: &str) -> Result<()> {
        *self.links.borrow_mut() = LinkIndex::default();
        self.pkg.name_gone();
        match self.lookup(id) {
            Some(e) => e.set_attr("Target", target),
            None => Err(
                gostd::errorf!(wrap err_no_relationship(); "{}: {id} in {}", err_no_relationship(), self.name),
            ),
        }
    }

    /// create makes an empty relationships part modelled on the package's own
    /// /_rels/.rels: the same prolog and root element with its namespace
    /// declarations, and no children.
    pub(crate) fn create(&self) -> Result<Document> {
        if self.source == "/" {
            return Err(err_no_package_rels());
        }
        self.pkg.registers_types()?; // refused before the part is added
        let model = self.pkg.rels("/")?.doc.get();
        let Some((model, root)) = model.and_then(|d| Some((d, d.root()?))) else {
            return Err(Error::of(NoModelRels {}));
        };
        let mut b = Vec::new();
        for c in model.node().children_seq().take_while(|c| *c != root) {
            b.extend_from_slice(&c.raw());
        }
        b.push(b'<');
        b.extend_from_slice(root.name().as_bytes());
        for a in root.attrs() {
            if a.name == "xmlns" || a.name.starts_with("xmlns:") {
                b.push(b' ');
                b.extend_from_slice(a.name.as_bytes());
                b.extend_from_slice(b"=\"");
                b.extend_from_slice(ooxml_tree::escape_text(&a.value).as_ref());
                b.push(b'"');
            }
        }
        b.extend_from_slice(b"></");
        b.extend_from_slice(root.name().as_bytes());
        b.push(b'>');
        let pt = self.pkg.add_part(&self.name, &b, "")?;
        let ct = self.pkg.content_types()?;
        if ct.lookup(&self.name).is_none() {
            let of_package = ct.lookup(PACKAGE_RELS_NAME);
            let ct_rels =
                of_package.unwrap_or_else(|| ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS.into());
            ct.set_override(&self.name, &ct_rels)?;
        }
        let doc = pt.tree()?;
        self.doc.set(Some(doc));
        Ok(doc)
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
pub(crate) struct NoModelRels {}

impl ErrorValue for NoModelRels {
    fn message(&self) -> String {
        "opc: cannot create a relationships part: package has no /_rels/.rels to model it on"
            .to_string()
    }
    fn is_target(&self, target: &Error) -> bool {
        target.same(&err_no_package_rels())
    }
}

/// resolve_target is Rels::target_part for a relationship of source ("/"
/// for the package).
pub(crate) fn resolve_target(source: &str, rel: &Relationship) -> Result<String> {
    if rel.external() {
        gostd::bail!("opc: relationship {} is external", rel.id);
    }
    let t = rel.target.split(['#', '?']).next().unwrap_or_default();
    if t.starts_with('/') {
        return Ok(path::clean(t));
    }
    let base = if source == "/" {
        "/".to_string()
    } else {
        path::dir(source)
    };
    Ok(path::join(&[&base, t]))
}
