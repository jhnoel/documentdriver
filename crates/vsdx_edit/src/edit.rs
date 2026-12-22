use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrNotFound is returned (wrapped, with what is missing) for a page
    /// or shape the drawing does not have: not_found.
    pub fn err_not_found = "vsdx edit: not found"
}

gostd::sentinel! {
    /// ErrNoPageSheet is returned (wrapped, with the page) by SetLayers and
    /// RenumberLayers for a page that read shows but whose Page element has
    /// no PageSheet to hold a Layer section (as libvisio tab-short-prefix.vsdx's page0).
    pub fn err_no_page_sheet = "vsdx edit: the page has no page sheet"
}

/// Unreadable is an operation's own target that cannot be edited safely
/// (unreadable_target): its part is missing, or its page part is not
/// well formed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Unreadable {
    /// Target is the address of what is unreadable ("page2").
    pub target: String,
    /// Detail says what is wrong (the contract's detail).
    pub detail: String,
}

impl gostd::ErrorValue for Unreadable {
    fn message(&self) -> String {
        todo!()
    }
}

/// vsdxNS is the Visio main vocabulary family (either spelling, 2012
/// first): new elements are unprefixed as Visio writes them, and the
/// part's own spelling is reused when it is in scope.
// PORT: the Go variable vsdxNS (edit.go:51); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn vsdx_ns() -> ooxml_edit::NS {
    todo!()
}

/// vsdxFormat is what the edit core needs from Visio: its namespaces,
/// the units the verifier compares, the complex type of an element and
/// the shapes a path must not step into.
// PORT: the Go variable vsdxFormat (edit.go:56); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn vsdx_format() -> ooxml_edit::Format {
    todo!()
}

/// visioType returns the schema complex type of a Visio element
/// ("v:Shape"): the "v" table is keyed by element name.
pub(crate) fn visio_type(e: impl Into<Option<Node>>) -> Option<String> {
    todo!()
}

/// isElem reports whether e is an element of local name in a Visio main
/// namespace (either spelling). The local name is compared first: most
/// elements a page holds are not Shapes, and resolving the namespace
/// walks the ancestors, so checking the local name first keeps the
/// common no-match case cheap.
pub(crate) fn is_elem(e: impl Into<Option<Node>>, local: &str) -> bool {
    todo!()
}

/// child returns the first direct element child of parent of local
/// name in a Visio main namespace (either spelling), or nil.
pub(crate) fn child(parent: Node, local: &str) -> Option<Node> {
    todo!()
}

/// units divides Visio parts for the verifier (plan.Units): page and
/// master contents, whose Shapes and Connects hold Shape and Connect
/// units. Every other part has no units and is declared as a whole.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Units {
}

impl plan::Units for Units {
    fn describe(&self, e: Option<Node>) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn has_units(&self, doc: Document) -> bool {
        todo!() // PORT: call the method of the same name
    }
    fn is_unit(&self, e: Option<Node>) -> bool {
        todo!() // PORT: call the method of the same name
    }
}

/// Units returns the Visio units the verifier compares (plan.Units),
/// for law harnesses that hold plans to the same division
/// (internal/laws).
pub fn units() -> Rc<dyn plan::Units> {
    todo!()
}

impl Units {
    /// HasUnits implements plan.Units: page and master contents parts.
    pub fn has_units(self, d: Document) -> bool {
        todo!()
    }

    /// IsUnit implements plan.Units.
    pub fn is_unit(self, e: impl Into<Option<Node>>) -> bool {
        todo!()
    }

    /// Describe implements plan.Units.
    pub fn describe(self, e: impl Into<Option<Node>>) -> String {
        todo!()
    }
}

/// Workspace is a plan transaction's view of the drawing.
#[derive(Clone)]
pub struct Workspace {
    pub(crate) tx: Option<Rc<plan::Tx>>,
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) core: Rc<ooxml_edit::Workspace>,
    pub(crate) doc: Rc<vsdx_doc::Document>,
    /// the pages.xml part, for page-sheet cells
    pub(crate) pages_part: String,
    /// shapes caches, per page part and on first use, the shape index
    /// of the page's tree (shapeIndex). InsertShape is the only write
    /// that adds shapes, and it updates the index as it inserts, so a
    /// lookup never has to walk the page again.
    pub(crate) shapes: RefCell<std::collections::BTreeMap<String, Rc<ShapeIndex>>>,
    /// pageIDs keeps, per page part, the highest shape ID held and the
    /// highest named over the transaction (pageIDs), across the writes
    /// that drop a page's shape index.
    pub(crate) page_ids: RefCell<std::collections::BTreeMap<String, Rc<PageIDs>>>,
    /// sheets are the shape and page sheet elements whose cells the
    /// plan wrote, in first-write order, with their parts: what
    /// SettleCells walks (settle.go).
    pub(crate) sheets: RefCell<Vec<WrittenSheet>>,
    /// sheetSeen indexes sheets by element.
    pub(crate) sheet_seen: RefCell<std::collections::HashMap<Node, bool>>,
    /// texts are the text parts each input shape had before the plan's
    /// first SetText on it (text.go), so a text set back to the input's
    /// can put them back.
    pub(crate) texts: RefCell<std::collections::HashMap<Node, Rc<TextOriginal>>>,
    /// grouped are the anchors of the shapes each group the plan made
    /// took in (groupanchor.go), so ungrouping it puts them back where
    /// they stood.
    pub(crate) grouped: RefCell<std::collections::HashMap<Node, Vec<GroupAnchor>>>,
}

impl plan::Workspace for Workspace {
    fn verify(&self) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// failing is the workspace of a package the edit layer refused.
#[derive(Clone, Debug)]
pub(crate) struct Failing {
    pub(crate) err: gostd::Error,
}

impl plan::Workspace for Failing {
    fn verify(&self) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl Failing {
    /// Verify returns the error that made opening the package fail.
    pub fn verify(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// Begin opens the drawing at path as a plan transaction. Chunk E1.
pub fn begin(path: &str, opts: &[plan::PlanOption]) -> std::result::Result<Option<Rc<Workspace>>, gostd::Error> {
    todo!()
}

/// openWorkspace binds an edit workspace to pkg: the edit core over
/// the Visio format and the package structure of doc.Open.
pub(crate) fn open_workspace(pkg: &Rc<opc::Package>) -> std::result::Result<Rc<Workspace>, gostd::Error> {
    todo!()
}

/// pagesPartName returns the pages.xml part of the drawing (the target
/// of the document part's pages relationship), or "" when it has none.
pub(crate) fn pages_part_name(pkg: &Rc<opc::Package>, doc_part: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

impl Workspace {
    /// Tx returns the plan transaction the workspace belongs to: it writes
    /// the working copy through plan.Tx (Commit, CommitTo, Finish*).
    pub fn tx(&self) -> Option<Rc<plan::Tx>> {
        todo!()
    }

    /// Doc returns the drawing as the workspace keeps it: the document
    /// opened with the workspace, whose page list the page operations keep
    /// current (page.add, page.rename, page.delete, page.reorder,
    /// page.set), so a page an earlier operation of the plan added is in
    /// it. doc.Open of Package reads the parts as they were opened and
    /// lacks such a page. Callers must not modify it.
    pub fn doc(&self) -> Rc<vsdx_doc::Document> {
        todo!()
    }

    /// Package returns the transaction's working copy.
    pub fn package(&self) -> Rc<opc::Package> {
        todo!()
    }

    /// Core returns the edit core's workspace: unit placement and the
    /// declared write set behind the shape writes.
    pub fn core(&self) -> Rc<ooxml_edit::Workspace> {
        todo!()
    }

    /// Verify checks the working copy against the declared write set (the
    /// plan.Workspace interface). Chunk E1.
    pub fn verify(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// pageTree resolves a parsed page address to its entry and the working
    /// tree of its part (Part.Tree() of the working copy).
    pub(crate) fn page_tree(&self, a: &vsdx_vsd::Address) -> std::result::Result<(vsdx_doc::PageEntry, String, Option<Document>), gostd::Error> {
        todo!()
    }
}

/// shapeID reads a Shape element's ID attribute as stored.
pub(crate) fn shape_id(e: Node) -> Option<u32> {
    todo!()
}

/// findShape returns the dup-th (1-based) shape with stored ID id in
/// root's tree, in document order (a group before its children), or
/// nil. It walks the whole tree iteratively (tree.Node.Walk); a
/// deleted shape (vsd.Deleted) and its subtree are not shapes.
pub(crate) fn find_shape(root: Node, id: u32, dup: i64) -> Option<Node> {
    todo!()
}

/// shapeIndex is the cached shape lookup of one page tree: every shape
/// of the page, nested shapes included, by stored ID in document
/// order (the dup-th shape of an ID is its index in the slice), the
/// largest stored live ID, and the last shape child of every Shapes
/// element, keyed by that element. A deleted shape (vsd.Deleted, a
/// master sub-shape an instance deleted) and its subtree are not
/// shapes: they are not in byID and their IDs count neither towards
/// largest nor as held, so Visio's marker ID 4294967295 does not
/// exhaust the ID space; their IDs are kept in deleted, so a new ID
/// never repeats one. It is built once, on first use, and InsertShape
/// updates it as it inserts. ids is the page part's ID record
/// (pageIDs), which outlives the index and which add keeps up to date.
#[derive(Clone)]
pub(crate) struct ShapeIndex {
    pub(crate) root: Node,
    pub(crate) ids: Option<Rc<PageIDs>>,
    pub(crate) largest: Cell<u32>,
    pub(crate) seen: Cell<bool>,
    pub(crate) by_id: RefCell<std::collections::BTreeMap<u32, Vec<Node>>>,
    pub(crate) deleted: RefCell<std::collections::BTreeMap<u32, bool>>,
    pub(crate) lasts: RefCell<std::collections::HashMap<Node, Node>>,
}

impl Workspace {
    /// shapeIndexFor returns the shape index of the page part, building it
    /// on first use (one walk of the page tree) and reusing it while the
    /// page tree is the same one it was built from.
    pub(crate) fn shape_index_for(&self, part: &str, root: Node) -> Rc<ShapeIndex> {
        todo!()
    }
}

impl ShapeIndex {
    /// addTree records every shape of the subtree at n in the index, in
    /// document order (idx.add), leaving out deleted shapes and their
    /// subtrees (idx.addDeleted).
    pub(crate) fn add_tree(&self, n: Node) {
        todo!()
    }

    /// addDeleted records the IDs of the deleted shape n and of every shape
    /// under it as IDs a new shape must not take; none of them is a shape
    /// of the index.
    pub(crate) fn add_deleted(&self, n: Node) {
        todo!()
    }

    /// add records shape n in the index: its stored ID (in document
    /// order, as the walk and the inserts visit shapes, and as held in the
    /// page's ID record) and as the last shape of its Shapes parent.
    pub(crate) fn add(&self, n: Node) {
        todo!()
    }

    /// find returns the dup-th (1-based) shape with stored ID id, or nil.
    pub(crate) fn find(&self, id: u32, dup: i64) -> Option<Node> {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrIDSpace is returned when a page has no shape ID left for a new
    /// shape: a live shape already holds the largest ID (4294967295) or
    /// the run of new IDs would pass it.
    pub fn err_id_space = "vsdx edit: the page's shape IDs are used up"
}

impl ShapeIndex {
    /// nextRun returns the first of n consecutive new shape IDs above the
    /// largest live shape ID (runAbove).
    pub(crate) fn next_run(&self, n: i64) -> std::result::Result<u32, gostd::Error> {
        todo!()
    }
}

/// runAbove returns the first of n consecutive shape IDs from one more
/// than top (1 when have is false), moved past any ID in deleted so no
/// new ID repeats one a deleted shape holds. It is ErrIDSpace when the
/// run would pass 4294967295.
pub(crate) fn run_above(top: u32, have: bool, deleted: &std::collections::BTreeMap<u32, bool>, n: i64) -> std::result::Result<u32, gostd::Error> {
    todo!()
}

impl Workspace {
    /// ensureChild makes sure container has a child of local name through
    /// the edit core, declaring container as a container when the child is
    /// new (its list of child units grows), and returns it. A container
    /// written in the empty-element form (a page part that is only
    /// <PageContents .../>) needs nothing more: plan.Verify compares a
    /// declared container's tags in the open form, so <X/> turning into
    /// <X>...</X> is no change of its own content.
    pub(crate) fn ensure_child(&self, part: &str, label: &str, container: Node, local: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// NextShapeID returns the next free shape ID of a page: one more than
    /// the highest ID among all its shapes, nested ones included (notes §9:
    /// duplicate IDs make Visio repair the file), and every ID the page
    /// names or held earlier in the transaction (ruling D11; shapeIndex.next).
    /// Chunk E1.
    pub fn next_shape_id(&self, page: &str) -> std::result::Result<u32, gostd::Error> {
        todo!()
    }

    /// InsertShape inserts a Shape element (emit's bytes) as the last child
    /// of the page's Shapes, or of the group's Shapes when parent is a group
    /// address, creating the Shapes element through the core when absent,
    /// and declares the page part changed. It returns the new address.
    /// Chunk E1.
    pub fn insert_shape(&self, page: &str, parent: &str, frag: &[u8]) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// shapesPos returns the position for a new shape at the end of the
    /// shape slot of shapes: after the last shape the index already knows
    /// (the last top-level shape, or the last shape of a group), with no
    /// scan of the shapes. A Shapes with no known shape, or with an
    /// element standing after its last known shape (one the schema does
    /// not place, which a scan alone can place against), goes through
    /// the core's SlotEnd as before.
    pub(crate) fn shapes_pos(&self, idx: &ShapeIndex, shapes: Node) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        todo!()
    }

    /// InsertConnects appends Connect rows to the page's Connects, creating
    /// it after Shapes when absent. Chunk E1.
    pub fn insert_connects(&self, page: &str, frags: &[Vec<u8>]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// connectPos returns the position for the i-th new Connect in connects:
    /// the end of the Connect slot for the first, right after the previous
    /// new Connect for the rest.
    pub(crate) fn connect_pos(&self, connects: Node, nodes: &[Node], i: i64) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        todo!()
    }

    /// SetText replaces a shape's own Text and its Character and Paragraph
    /// sections with emit.TextXML's bytes (sections placed by the
    /// corpus-derived child order). Chunk E1.
    pub fn set_text(&self, shape: &str, sections: &[u8], text: &[u8]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// SetCells sets shape-level or page-sheet cells (name, V, U, F; an
    /// empty F removes the formula) on the addressed shape or page sheet,
    /// creating Cell elements in child order. Chunk E1.
    pub fn set_cells(&self, at: &str, cells: &[EditCell]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// setShapeCells writes cells into the direct Cell children of a shape.
    pub(crate) fn set_shape_cells(&self, at: &str, a: &vsdx_vsd::Address, cells: &[EditCell]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// setPageSheetCells writes cells into the PageSheet of a page in
    /// pages.xml (declared as a whole: it has no units).
    pub(crate) fn set_page_sheet_cells(&self, at: &str, a: &vsdx_vsd::Address, cells: &[EditCell]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// findPageSheet returns the PageSheet element of the pageDup-th Page
/// with stored ID id in the pages.xml tree (the root's Page children,
/// in stored order), or nil.
pub(crate) fn find_page_sheet(root: Node, id: u32, dup: i64) -> Option<Node> {
    todo!()
}

/// writeCells sets cells on h's element el: an existing direct Cell
/// with the name gets V, U and F (an empty U or F removes the
/// attribute), a new one is appended at the end of the Cell slot in
/// child order. An Inherits or Drop cell removes the cell of its name
/// this plan created; otherwise an Inherits cell is written as any
/// other, and a Drop cell writes nothing.
pub(crate) fn write_cells(h: &ooxml_edit::Handle, el: Node, cells: &[EditCell]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// setOrRemove sets attribute name on e to value, removing it when
/// value is "".
pub(crate) fn set_or_remove(h: &ooxml_edit::Handle, e: impl Into<Option<Node>>, name: &str, value: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// findCell returns the first direct Cell child of el with N equal to
/// name, or nil.
pub(crate) fn find_cell(el: Node, name: &str) -> Option<Node> {
    todo!()
}

/// Cell is one cell a write sets. Inherits marks a value equal to the
/// one the shape shows without a cell of its own (from its master or
/// style): a cell of that name this plan created is removed instead of
/// written, so a value set and restored in one plan leaves the input's
/// bytes; any other cell is written as usual. Drop marks a cell the write leaves
/// to inheritance (a solid fill's background): a cell of that name this
/// plan created is removed, and nothing else is written (V, U and F are
/// unused).
///
/// (Go: `Cell`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EditCell {
    pub n: String,
    pub v: String,
    pub u: String,
    pub f: String,
    pub inherits: bool,
    pub drop: bool,
}
