use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// VMLShape is one top-level element of a VML drawing other than
/// o:shapelayout and v:shapetype.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VMLShape {
    /// Start and End are its byte span.
    pub start: i64,
    pub end: i64,
    /// Note is true for a shape whose x:ClientData has ObjectType Note;
    /// Row and Col are its x:Row and x:Column plus one (1-based, as a
    /// Comment's), CellOK whether both parsed.
    pub note: bool,
    pub row: i64,
    pub col: i64,
    pub cell_ok: bool,
    /// Type is the shape's type attribute ("#_x0000_t202"), "" when
    /// absent.
    pub type_: String,
}

/// VML is a VML drawing read by ReadVML. Offsets are into its text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VML {
    /// V, O and X are the prefixes the root declares for the VML, Office
    /// and Excel namespaces ("" when it declares none).
    pub v: String,
    pub o: String,
    pub x: String,
    /// ContentEnd is the start of the root's end tag, where a new shape
    /// goes.
    pub content_end: i64,
    /// IDMap are the o:idmap data blocks; MaxShapeID is the largest N
    /// of the shape ids _x0000_sN (0 for none).
    pub id_map: Vec<i64>,
    pub max_shape_id: i64,
    /// NoteType is true when a v:shapetype has id _x0000_t202 (the
    /// text-box type Excel's notes use); NoteTypeStart and NoteTypeEnd
    /// are the first such element's span.
    pub note_type: bool,
    pub note_type_start: i64,
    pub note_type_end: i64,
    /// Shapes are the root's other children, in order.
    pub shapes: Vec<VMLShape>,
}

impl VML {
    /// Note returns the index of the note shape on cell (row, col)
    /// (1-based), or -1; n counts the note shapes on it.
    pub fn note(&self, row: i64, col: i64) -> (i64, i64) {
        todo!()
    }
}

/// ReadVML reads xml, a VML drawing. Errors: xml that is not well-formed
/// XML, a root other than an unprefixed xml element (or a self-closing
/// one), an o:idmap whose data is not a list of numbers, or a note shape
/// whose x:Row or x:Column is not a number.
pub fn read_vml(xml: &str) -> std::result::Result<VML, gostd::Error> {
    todo!()
}

/// vmlVisitor is ReadVML's scan.
#[derive(Clone, Debug, Default)]
pub(crate) struct VmlVisitor {
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) depth: i64,
    pub(crate) root: bool,
    pub(crate) m: VML,
    /// cur is the top-level shape being read; client the depth of its
    /// note ClientData (0 outside one); field the x:Row or x:Column being
    /// read.
    pub(crate) cur: VMLShape,
    pub(crate) client: i64,
    pub(crate) field: String,
    pub(crate) text: String,
    pub(crate) row: String,
    pub(crate) col: String,
    /// noteType is set from the note type's start to its end.
    pub(crate) note_type: bool,
    pub(crate) err: Option<gostd::Error>,
}

impl ooxml_tree::Visitor for VmlVisitor {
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

impl VmlVisitor {
    /// Start reads the root's declarations, idmap, shapetypes and shapes.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// attrIn returns the attribute local of n in namespace uri, or an
/// unprefixed one of that name.
pub(crate) fn attr_in(ns: &ooxml_tree::NSStack, n: Node, uri: &str, local: &str) -> Option<String> {
    todo!()
}

impl VmlVisitor {
    /// End records a shape and a note's row and column.
    pub fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf collects x:Row and x:Column text.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
