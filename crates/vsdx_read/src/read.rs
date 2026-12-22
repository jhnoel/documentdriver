use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Options are the read options of the command line.
#[derive(Clone, Default)]
pub struct Options {
    /// Units is "pt" (default) or "in".
    pub units: String,
    /// Detail is "", "sites" or "full".
    pub detail: String,
    /// IDs keeps only these objects and their descendants.
    pub ids: Vec<String>,
    /// Region keeps objects whose box intersects x, y, w, h (view units).
    pub region: Option<[f64; 4]>,
    /// Checkpoint, when not nil, is passed to model.Options.Checkpoint:
    /// the memory gate's mark inside the page build (chunk RM2; field
    /// landed by the designer). The CLI leaves it nil.
    pub checkpoint: Option<Rc<dyn Fn(&str)>>,
}

/// Summary is read without --page or --master.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub struct Summary {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "pages")]
    pub pages: Vec<PageEntry>,
    #[tag(json = "masters")]
    pub masters: Vec<MasterEntry>,
    /// ValuesStale is set when the document asks Visio to recalculate
    /// on open (RecalcDocument): cached values may be out of date.
    #[tag(json = "values_stale,omitempty")]
    pub values_stale: bool,
    /// Properties are the core properties docProps/core.xml holds, by key
    /// (coreprops.Fields; only those present, {} when none); a part that
    /// cannot be read is a note.
    #[tag(json = "properties")]
    pub properties: std::collections::BTreeMap<String, String>,
    #[tag(json = "notes")]
    pub notes: Vec<Note>,
}

/// PageEntry is one page of the summary, in pages.xml order.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub struct PageEntry {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "background,omitempty")]
    pub background: bool,
    #[tag(json = "background_page,omitempty")]
    pub back_page: String,
    #[tag(json = "size,omitempty")]
    pub size: Vec<gostd::json::Number>,
    #[tag(json = "orientation,omitempty")]
    pub orientation: String,
    #[tag(json = "print_orientation,omitempty")]
    pub print_orientation: String,
    /// Objects is nil when the page part cannot be found or read: the
    /// count is not derived, and a note says why.
    #[tag(json = "objects,omitempty")]
    pub objects: Option<i64>,
}

/// MasterEntry is one master of the summary, in masters.xml order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct MasterEntry {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "name_u,omitempty")]
    pub name_u: String,
    #[tag(json = "hidden,omitempty")]
    pub hidden: bool,
    /// Objects is nil when the master part cannot be found or read.
    #[tag(json = "objects,omitempty")]
    pub objects: Option<i64>,
}

/// Note is contract section 4's {at, reason}.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct Note {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "reason")]
    pub reason: String,
}

/// Document reads the summary of the package in input. Page object
/// counts come from a streaming tree.Scan of each page (no tree kept).
/// Chunk R1.
pub fn document(input: &[u8], base: &str) -> std::result::Result<Summary, gostd::Error> {
    todo!()
}

/// wrapPart names part in err's context without adding a second
/// "vsdx:" when err already carries one: the part context alone is
/// wrapped as "<part>: <err>" then. Chunk MF6.
pub(crate) fn wrap_part(part: &str, err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// countObjects counts the Shape elements of the part at part in pkg
/// with a streaming tree.ScanString, dropping the part's cached bytes
/// after (Part.Forget) so one page is held at a time. Chunk R1. A part
/// whose root is not root (PageContents or MasterContents) in a Visio
/// main namespace is an error, as the page and master readers report
/// it, never a count.
pub(crate) fn count_objects(pkg: &Rc<opc::Package>, part: &str, root: &str) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// shapeCounter counts Shape elements in a tree.Scan visitor, resolving
/// namespaces through a tree.NSStack (Scan reports nodes without their
/// ancestors' declarations). Chunk R1.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShapeCounter {
    pub(crate) ns: ooxml_tree::NSStack,
    /// part and root are the part scanned and the root element it must
    /// have in a Visio main namespace.
    pub(crate) part: String,
    pub(crate) root: String,
    /// errRoot is the error Start returns for another root, made once
    /// (notRoot), so countObjects tells it from the scanner's own.
    pub(crate) err_root: Option<gostd::Error>,
    /// count is the Shape elements in a Visio main namespace seen so far.
    pub(crate) count: i64,
    /// depth is the open elements; deletedAt is the depth of the open
    /// deleted shape (vsd.Deleted) whose subtree is not counted, 0 when
    /// none is open.
    pub(crate) depth: i64,
    pub(crate) deleted_at: i64,
}

impl ooxml_tree::Visitor for ShapeCounter {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl ShapeCounter {
    /// Start records the namespace declarations of element n, refuses a
    /// root other than c.root in a Visio main namespace, and counts n
    /// when it is a Shape in a Visio main namespace, leaving out a deleted
    /// shape and everything under it (they are not objects).
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End drops the namespace declarations of the innermost element and
    /// closes the deleted shape's subtree when it ends.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// notRoot returns the error of a part whose root is not c.root in a
    /// Visio main namespace, the same value on every call.
    pub(crate) fn not_root(&mut self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf ignores the non-element node n.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
