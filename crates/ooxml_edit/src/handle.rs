use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

gostd::sentinel! {
    /// ErrBranch is returned when an edit cannot be applied to every branch
    /// element of a handle (every mc:AlternateContent branch of an object):
    /// the same change is made in every branch, or none.
    pub fn err_branch = "edit: cannot apply to every mc:AlternateContent branch"
}

/// Handle is a write handle on one addressed thing: its branch elements
/// (one outside mc:AlternateContent; one per branch inside). Its methods
/// are the only mutators operation code uses; each applies to every
/// branch or fails before changing anything. A Handle is obtained from
/// Workspace.Target, which declares its elements in the write set (or
/// Peek, which declares nothing).
#[derive(Clone)]
pub struct Handle {
    pub(crate) w: Rc<Workspace>,
    pub(crate) part: String,
    pub(crate) label: String,
    /// [0] is the projected branch
    pub(crate) br: Vec<Node>,
    /// reg, when set, makes the handle a region (see Region): the verbs
    /// work on any element of it, crossing units, instead of only inside
    /// the branch elements.
    pub(crate) reg: Option<Rc<Region>>,
}

impl Branched for Handle {
    /// Branches returns the number of branch elements (1 outside
    /// mc:AlternateContent).
    fn branches(&self) -> i64 {
        self.br.len() as i64
    }
}

impl Handle {
    /// Part returns the name of the part the handle's elements are in.
    pub fn part(&self) -> &str {
        &self.part
    }

    pub fn branches(&self) -> i64 {
        self.br.len() as i64
    }

    /// Elem returns the element of branch i (0 is the projected branch) for
    /// reading. Callers must not mutate it; the architecture test forbids tree
    /// mutators outside the edit core.
    pub fn elem(&self, i: i64) -> Node {
        self.br[i as usize]
    }

    /// resolve finds the element at path p under branch element e, refusing to
    /// step onto an element the format bounds (another object). It returns
    /// nil without error when the path does not exist.
    pub(crate) fn resolve(&self, e: Node, p: &Path) -> Result<Option<Node>> {
        let mut cur = e;
        for n in &p.0 {
            let Some(next) = cur.elements_seq().find(|&c| n.matches(c)) else {
                return Ok(None);
            };
            if self.w.bounds(next) {
                return Err(errorf!("edit: path {p} steps into another object"));
            }
            cur = next;
        }
        Ok(Some(cur))
    }

    /// Find returns the element at path p in the projected branch for
    /// reading, or nil.
    pub fn find(&self, p: &Path) -> Option<Node> {
        self.find_in(0, p)
    }

    /// FindIn returns the element at path p in branch i for reading, or nil.
    pub fn find_in(&self, i: i64, p: &Path) -> Option<Node> {
        self.resolve(self.br[i as usize], p).ok().flatten()
    }

    /// need resolves p in branch i, failing unless the branch has it.
    pub(crate) fn need(&self, i: usize, p: &Path) -> Result<Node> {
        match self.resolve(self.br[i], p)? {
            Some(n) => Ok(n),
            None => Err(wrapf!(
                err_branch(),
                "{} has no {p} in branch {i}",
                self.label
            )),
        }
    }

    /// all resolves p in every branch, failing unless every branch has it.
    pub(crate) fn all(&self, p: &Path) -> Result<Vec<Node>> {
        (0..self.br.len()).map(|i| self.need(i, p)).collect()
    }

    /// SetAttr sets attribute name to value on the element at p in every
    /// branch. Setting the value an attribute already has changes nothing.
    pub fn set_attr(&self, p: &Path, name: &str, value: &str) -> Result<()> {
        self.all(p)?
            .into_iter()
            .try_for_each(|n| n.set_attr(name, value))
    }

    /// RemoveAttr removes attribute name from the element at p in every
    /// branch.
    pub fn remove_attr(&self, p: &Path, name: &str) -> Result<()> {
        for n in self.all(p)? {
            n.remove_attr(name);
        }
        Ok(())
    }
}

/// Attr is an attribute name: a local name, in a namespace family when
/// the attribute is qualified (w:val), or unqualified (val) when NS has no
/// URIs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attr {
    pub ns: NS,
    pub local: String,
}

impl Handle {
    /// SetChecked sets attribute a to value on the element at p in every
    /// branch after checking value against the attribute's simple type in the
    /// schema table (schema.CheckAttr on the complex type the path reaches,
    /// which tabulates attributes by local name). It fails, changing nothing,
    /// when the element's type or the attribute is not tabulated, the value
    /// is outside its type, or a branch lacks the element. A qualified
    /// attribute is written in the family's URI in scope at the element
    /// (reusing its prefix), else with the family's prefix.
    pub fn set_checked(&self, p: &Path, a: &Attr, value: &str) -> Result<()> {
        let nodes = self.all(p)?;
        for (i, &b) in self.br.iter().enumerate() {
            let typ = self.type_of(b, p)?;
            if let Err(e) = ooxml_schema::check_attr(&typ, &a.local, value) {
                return Err(errorf!(wrap e; "{}: branch {i}: {e}", self.label));
            }
        }
        for n in nodes {
            if a.ns.uris.is_empty() {
                n.set_attr(&a.local, value)?;
            } else {
                n.set_attr_ns(a.ns.uri_at(n), a.ns.prefix, &a.local, value)?;
            }
        }
        Ok(())
    }
}

/// AttrEdit is one attribute change: set Name to Value on the element at
/// Path, or remove Name when Remove is set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttrEdit {
    pub path: Path,
    pub name: String,
    pub value: String,
    pub remove: bool,
}

impl Handle {
    /// ApplyEach applies edits[i] to branch i, for values that differ between
    /// branches (a slide-space transform stored under different parents). It
    /// fails before changing anything unless there is one list per branch and
    /// every path exists in its branch.
    pub fn apply_each(&self, edits: &[Vec<AttrEdit>]) -> Result<()> {
        if edits.len() != self.br.len() {
            return Err(wrapf!(
                err_branch(),
                "{} edit lists for {} branches",
                edits.len(),
                self.br.len()
            ));
        }
        let mut changes = Vec::new();
        for (i, list) in edits.iter().enumerate() {
            for e in list {
                changes.push((self.need(i, &e.path)?, e));
            }
        }
        for (n, e) in changes {
            if e.remove {
                n.remove_attr(&e.name);
            } else {
                n.set_attr(&e.name, &e.value)?;
            }
        }
        Ok(())
    }
}

/// Locator finds, for reading or an attribute edit, an element inside a
/// branch element, or nil. It lets a format address elements a fixed path
/// cannot (a child whose name varies by object kind).
pub type Locator = Rc<dyn Fn(Node) -> Option<Node>>;

impl Handle {
    /// located runs loc in every branch, failing unless every branch has the
    /// element and it lies inside the branch element (and inside no element
    /// the format bounds below it). what names it in errors.
    pub(crate) fn located(
        &self,
        loc: &mut dyn FnMut(Node) -> Option<Node>,
        what: &str,
    ) -> Result<Vec<Node>> {
        let mut nodes = Vec::with_capacity(self.br.len());
        for (i, &b) in self.br.iter().enumerate() {
            let Some(n) = loc(b) else {
                return Err(wrapf!(
                    err_branch(),
                    "{} has no {what} in branch {i}",
                    self.label
                ));
            };
            let mut p = n;
            while p != b {
                if p != n && self.w.bounds(p) {
                    return Err(errorf!(
                        "edit: {what} of {} is inside another object",
                        self.label
                    ));
                }
                p = p.parent().ok_or_else(|| {
                    errorf!("edit: {what} of {} is outside branch {i}", self.label)
                })?;
            }
            nodes.push(n);
        }
        Ok(nodes)
    }

    /// SetAttrAt sets attribute name to value on the element loc finds in
    /// every branch (what names it in errors). It fails, changing nothing,
    /// unless every branch has it.
    pub fn set_attr_at(
        &self,
        loc: &mut dyn FnMut(Node) -> Option<Node>,
        what: &str,
        name: &str,
        value: &str,
    ) -> Result<()> {
        self.located(loc, what)?
            .into_iter()
            .try_for_each(|n| n.set_attr(name, value))
    }

    /// RemoveAttrAt removes attribute name, where present, from the element
    /// loc finds in every branch (what names it in errors). It fails, changing
    /// nothing, unless every branch has the element.
    pub fn remove_attr_at(
        &self,
        loc: &mut dyn FnMut(Node) -> Option<Node>,
        what: &str,
        name: &str,
    ) -> Result<()> {
        for n in self.located(loc, what)? {
            if n.attr(name).is_some() {
                n.remove_attr(name);
            }
        }
        Ok(())
    }

    /// SetChildAttr sets attribute name to value on the first child element
    /// of the element at p for which pick reports true, in every branch (what
    /// names the child in errors). Setting the value it already has changes
    /// nothing. It fails, changing nothing, unless every branch has the child.
    pub fn set_child_attr(
        &self,
        p: &Path,
        pick: &mut dyn FnMut(Node) -> bool,
        what: &str,
        name: &str,
        value: &str,
    ) -> Result<()> {
        let mut kids = Vec::with_capacity(self.br.len());
        for (i, n) in self.all(p)?.into_iter().enumerate() {
            match n.elements_seq().find(|&c| pick(c)) {
                Some(c) => kids.push(c),
                None => {
                    return Err(wrapf!(
                        err_branch(),
                        "{} has no {what} in branch {i}",
                        self.label
                    ));
                }
            }
        }
        kids.into_iter().try_for_each(|k| k.set_attr(name, value))
    }

    /// SetChildrenAttr is SetChildAttr for one child after another: for each
    /// entry of values, a key and a value, it sets attribute name to the value
    /// on the first child element whose attribute by is the key. what names
    /// the child of a key in errors.
    pub fn set_children_attr(
        &self,
        p: &Path,
        by: &str,
        what: &dyn Fn(&str) -> String,
        name: &str,
        values: &[[String; 2]],
    ) -> Result<()> {
        let mut kids = Vec::with_capacity(self.br.len());
        for n in self.all(p)? {
            let mut named = HashMap::new();
            for c in n.elements_seq() {
                named.entry(c.attr(by).unwrap_or_default()).or_insert(c);
            }
            kids.push(named);
        }
        for [key, value] in values {
            let mut found = Vec::with_capacity(kids.len());
            for (i, named) in kids.iter().enumerate() {
                let Some(c) = named.get(key.as_str()) else {
                    return Err(wrapf!(
                        err_branch(),
                        "{} has no {} in branch {i}",
                        self.label,
                        what(key)
                    ));
                };
                found.push(*c);
            }
            for c in found {
                c.set_attr(name, value)?;
            }
        }
        Ok(())
    }

    /// Remove removes the element at p from every branch. It changes nothing
    /// when no branch has it, and fails (changing nothing) when only some do.
    pub fn remove(&self, p: &Path) -> Result<()> {
        let mut nodes = Vec::with_capacity(self.br.len());
        for &b in &self.br {
            nodes.extend(self.resolve(b, p)?);
        }
        if nodes.is_empty() {
            return Ok(());
        }
        if nodes.len() != self.br.len() {
            return Err(wrapf!(
                err_branch(),
                "{} has {p} in only some branches",
                self.label
            ));
        }
        nodes.into_iter().try_for_each(Node::remove)
    }

    /// RemoveChildren removes every child element of the element at p for
    /// which drop reports true, in every branch. It fails, changing nothing,
    /// unless every branch has the element at p.
    pub fn remove_children(&self, p: &Path, drop: &mut dyn FnMut(Node) -> bool) -> Result<()> {
        for n in self.all(p)? {
            for c in n.elements() {
                if drop(c) {
                    n.remove_child(c)?;
                }
            }
        }
        Ok(())
    }
}

/// relAttr sets the relationships-namespace attribute local on e, reusing
/// the attribute or the prefix in scope, else declaring r on e.
pub(crate) fn rel_attr(e: Node, local: &str, value: &str) -> Result<()> {
    let uri = match REL.uris.iter().find(|u| e.attr_ns(u, local).is_some()) {
        Some(u) => u,
        None => REL.uri_at(e),
    };
    e.set_attr_ns(uri, "r", local, value)
}

impl Handle {
    /// SetRelAttr sets the relationship-id attribute local (r:id, r:embed,
    /// r:link) of the element at p in every branch, in the relationships
    /// namespace in scope there. It fails, changing nothing, unless every
    /// branch has the element.
    pub fn set_rel_attr(&self, p: &Path, local: &str, value: &str) -> Result<()> {
        self.all(p)?
            .into_iter()
            .try_for_each(|n| rel_attr(n, local, value))
    }
}

/// extOf returns the ext child with the given uri in the extension list
/// lst (a:extLst, p:extLst, ...) of e, or nil. Extensions are named ext in
/// their list's namespace in every OOXML vocabulary.
pub(crate) fn ext_of(e: Node, lst: &Name, uri: &str) -> Option<Node> {
    let l = e.elements_seq().find(|&c| lst.matches(c))?;
    l.elements_seq()
        .find(|&x| lst.ns.is(x, "ext") && x.attr("uri").as_deref().unwrap_or("") == uri)
}

impl Handle {
    /// ExtChild returns, for reading, the child named (space, local) of the
    /// extension with the given uri in the extension list lst of the element
    /// at p in branch i, or nil.
    pub fn ext_child(
        &self,
        i: i64,
        p: &Path,
        lst: &Name,
        uri: &str,
        space: &str,
        local: &str,
    ) -> Option<Node> {
        let x = ext_of(self.find_in(i, p)?, lst, uri)?;
        x.elements_seq()
            .find(|c| c.space() == space && c.local() == local)
    }

    /// SetExtRelAttr sets the relationship-id attribute local of the child
    /// (space, child) of extension uri in the list lst under the element at p,
    /// in every branch. It fails, changing nothing, unless every branch has
    /// that child.
    #[allow(clippy::too_many_arguments)] // Go's signature
    pub fn set_ext_rel_attr(
        &self,
        p: &Path,
        lst: &Name,
        uri: &str,
        space: &str,
        child: &str,
        local: &str,
        value: &str,
    ) -> Result<()> {
        let mut nodes = Vec::with_capacity(self.br.len());
        for i in 0..self.branches() {
            match self.ext_child(i, p, lst, uri, space, child) {
                Some(n) => nodes.push(n),
                None => {
                    return Err(wrapf!(
                        err_branch(),
                        "{} has no extension {uri} with {child} in branch {i}",
                        self.label
                    ));
                }
            }
        }
        nodes
            .into_iter()
            .try_for_each(|n| rel_attr(n, local, value))
    }

    /// RemoveExt removes the extension with the given uri from the list lst of
    /// the element at p in every branch, and the list when nothing is left in
    /// it. It changes nothing when no branch has the extension, and fails,
    /// changing nothing, when only some do.
    pub fn remove_ext(&self, p: &Path, lst: &Name, uri: &str) -> Result<()> {
        let mut exts = Vec::with_capacity(self.br.len());
        for &b in &self.br {
            exts.extend(self.resolve(b, p)?.and_then(|e| ext_of(e, lst, uri)));
        }
        if exts.is_empty() {
            return Ok(());
        }
        if exts.len() != self.br.len() {
            return Err(wrapf!(
                err_branch(),
                "{} has extension {uri} in only some branches",
                self.label
            ));
        }
        for x in exts {
            let l = parent_of(x)?;
            x.remove()?;
            if !l.has_elements() {
                l.remove()?;
            }
        }
        Ok(())
    }
}
