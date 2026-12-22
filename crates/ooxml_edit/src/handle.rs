use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
    fn branches(&self) -> i64 {
        todo!() // PORT: call the method of the same name
    }
}

impl Handle {
    /// Part returns the name of the part the handle's elements are in.
    pub fn part(&self) -> String {
        todo!()
    }

    /// Branches returns the number of branch elements (1 outside
    /// mc:AlternateContent).
    pub fn branches(&self) -> i64 {
        todo!()
    }

    /// Elem returns the element of branch i (0 is the projected branch) for
    /// reading. Callers must not mutate it; the architecture test forbids tree
    /// mutators outside the edit core.
    pub fn elem(&self, i: i64) -> Node {
        todo!()
    }

    /// resolve finds the element at path p under branch element e, refusing to
    /// step onto an element the format bounds (another object). It returns
    /// nil without error when the path does not exist.
    pub(crate) fn resolve(&self, e: Node, p: &Path) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!()
    }

    /// Find returns the element at path p in the projected branch for
    /// reading, or nil.
    pub fn find(&self, p: &Path) -> Option<Node> {
        todo!()
    }

    /// FindIn returns the element at path p in branch i for reading, or nil.
    pub fn find_in(&self, i: i64, p: &Path) -> Option<Node> {
        todo!()
    }

    /// all resolves p in every branch, failing unless every branch has it.
    pub(crate) fn all(&self, p: &Path) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }

    /// SetAttr sets attribute name to value on the element at p in every
    /// branch. Setting the value an attribute already has changes nothing.
    pub fn set_attr(&self, p: &Path, name: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RemoveAttr removes attribute name from the element at p in every
    /// branch.
    pub fn remove_attr(&self, p: &Path, name: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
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
    pub fn set_checked(&self, p: &Path, a: &Attr, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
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
    pub fn apply_each(&self, edits: &[Vec<AttrEdit>]) -> std::result::Result<(), gostd::Error> {
        todo!()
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
    pub(crate) fn located(&self, loc: &mut dyn FnMut(Node) -> Option<Node>, what: &str) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }

    /// SetAttrAt sets attribute name to value on the element loc finds in
    /// every branch (what names it in errors). It fails, changing nothing,
    /// unless every branch has it.
    pub fn set_attr_at(&self, loc: &mut dyn FnMut(Node) -> Option<Node>, what: &str, name: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RemoveAttrAt removes attribute name, where present, from the element
    /// loc finds in every branch (what names it in errors). It fails, changing
    /// nothing, unless every branch has the element.
    pub fn remove_attr_at(&self, loc: &mut dyn FnMut(Node) -> Option<Node>, what: &str, name: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// SetChildAttr sets attribute name to value on the first child element
    /// of the element at p for which pick reports true, in every branch (what
    /// names the child in errors). Setting the value it already has changes
    /// nothing. It fails, changing nothing, unless every branch has the child.
    pub fn set_child_attr(&self, p: &Path, pick: &mut dyn FnMut(Node) -> bool, what: &str, name: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Remove removes the element at p from every branch. It changes nothing
    /// when no branch has it, and fails (changing nothing) when only some do.
    pub fn remove(&self, p: &Path) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RemoveChildren removes every child element of the element at p for
    /// which drop reports true, in every branch. It fails, changing nothing,
    /// unless every branch has the element at p.
    pub fn remove_children(&self, p: &Path, drop: &mut dyn FnMut(Node) -> bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// relAttr sets the relationships-namespace attribute local on e, reusing
/// the attribute or the prefix in scope, else declaring r on e.
pub(crate) fn rel_attr(e: Node, local: &str, value: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Handle {
    /// SetRelAttr sets the relationship-id attribute local (r:id, r:embed,
    /// r:link) of the element at p in every branch, in the relationships
    /// namespace in scope there. It fails, changing nothing, unless every
    /// branch has the element.
    pub fn set_rel_attr(&self, p: &Path, local: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// extOf returns the ext child with the given uri in the extension list
/// lst (a:extLst, p:extLst, ...) of e, or nil. Extensions are named ext in
/// their list's namespace in every OOXML vocabulary.
pub(crate) fn ext_of(e: Node, lst: &Name, uri: &str) -> Option<Node> {
    todo!()
}

impl Handle {
    /// ExtChild returns, for reading, the child named (space, local) of the
    /// extension with the given uri in the extension list lst of the element
    /// at p in branch i, or nil.
    pub fn ext_child(&self, i: i64, p: &Path, lst: &Name, uri: &str, space: &str, local: &str) -> Option<Node> {
        todo!()
    }

    /// SetExtRelAttr sets the relationship-id attribute local of the child
    /// (space, child) of extension uri in the list lst under the element at p,
    /// in every branch. It fails, changing nothing, unless every branch has
    /// that child.
    pub fn set_ext_rel_attr(&self, p: &Path, lst: &Name, uri: &str, space: &str, child: &str, local: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RemoveExt removes the extension with the given uri from the list lst of
    /// the element at p in every branch, and the list when nothing is left in
    /// it. It changes nothing when no branch has the extension, and fails,
    /// changing nothing, when only some do.
    pub fn remove_ext(&self, p: &Path, lst: &Name, uri: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
