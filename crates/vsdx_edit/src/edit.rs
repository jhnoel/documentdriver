use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Kind;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrNotFound is returned (wrapped, with what is missing) for a page
    /// or shape the drawing does not have: not_found.
    pub fn err_not_found = "not in the drawing"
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
        format!("{}: {}", self.target, self.detail)
    }
}

/// An Unreadable error for target with detail.
pub(crate) fn unreadable(target: &str, detail: &str) -> gostd::Error {
    gostd::Error::of(Unreadable {
        target: target.to_string(),
        detail: detail.to_string(),
    })
}

/// Wraps e with the package's prefix ("vsdx edit: ").
pub(crate) fn wrap_edit(e: gostd::Error) -> gostd::Error {
    gostd::errorf!(wrap e; "vsdx edit: {e}")
}

/// The wrapped ErrNotFound error naming what is missing.
pub(crate) fn not_found_at(at: &str) -> gostd::Error {
    let e = err_not_found();
    gostd::errorf!(wrap e; "{e}: {at}")
}

/// Parses page, which must be the address of a page.
pub(crate) fn want_page(page: &str) -> std::result::Result<vsdx_vsd::Address, gostd::Error> {
    let a = vsdx_vsd::parse(page).map_err(wrap_edit)?;
    if a.kind != vsdx_vsd::KIND_PAGE || a.in_master {
        return Err(gostd::errorf!(
            "vsdx edit: {page}: want a page address (page0)"
        ));
    }
    Ok(a)
}

/// Parses shape, which must be the address of a shape on a page.
pub(crate) fn want_page_shape(shape: &str) -> std::result::Result<vsdx_vsd::Address, gostd::Error> {
    let a = vsdx_vsd::parse(shape).map_err(wrap_edit)?;
    if a.kind != vsdx_vsd::KIND_SHAPE || a.in_master {
        return Err(gostd::errorf!(
            "vsdx edit: {shape}: want a page shape address (page0/s5)"
        ));
    }
    Ok(a)
}

/// The address of the page a shape address is on.
pub(crate) fn page_of(a: &vsdx_vsd::Address) -> vsdx_vsd::Address {
    vsdx_vsd::Address {
        kind: vsdx_vsd::KIND_PAGE,
        container: a.container,
        page_dup: a.page_dup,
        ..Default::default()
    }
}

/// An attribute the core sets on a node it inserts.
pub(crate) fn node_attr(node: Node, name: &str, value: String) -> ooxml_edit::NodeAttr {
    ooxml_edit::NodeAttr {
        node,
        name: name.to_string(),
        value,
    }
}

/// vsdxNS is the Visio main vocabulary family (either spelling, 2012
/// first): new elements are unprefixed as Visio writes them, and the
/// part's own spelling is reused when it is in scope.
pub(crate) fn vsdx_ns() -> ooxml_edit::NS {
    ooxml_edit::NS {
        uris: &[vsdx_vsd::NS_MAIN2012, vsdx_vsd::NS_CORE2011],
        prefix: "",
        table: "v",
    }
}

/// vsdxFormat is what the edit core needs from Visio: its namespaces,
/// the units the verifier compares, the complex type of an element and
/// the shapes a path must not step into.
pub(crate) fn vsdx_format() -> ooxml_edit::Format {
    ooxml_edit::Format {
        vocab: ooxml_edit::Vocab(vec![vsdx_ns(), ooxml_edit::REL]),
        units: units(),
        type_: Some(Rc::new(|e: Node| visio_type(e).map(Into::into))),
        bound: Some(Rc::new(|e: Node| is_elem(e, vsdx_vsd::ELEM_SHAPE))),
        property_choices: std::collections::BTreeMap::new(),
    }
}

/// visioType returns the schema complex type of a Visio element
/// ("v:Shape"): the "v" table is keyed by element name.
pub(crate) fn visio_type(e: impl Into<Option<Node>>) -> Option<String> {
    let e = e.into()?;
    if e.kind() != Kind::ElementNode || !vsdx_vsd::is_main(e.space()) {
        return None;
    }
    let typ = format!("v:{}", e.local());
    ooxml_schema::slots(&typ)?;
    Some(typ)
}

/// isElem reports whether e is an element of local name in a Visio main
/// namespace (either spelling). The local name is compared first: most
/// elements a page holds are not Shapes, and resolving the namespace
/// walks the ancestors, so checking the local name first keeps the
/// common no-match case cheap.
pub(crate) fn is_elem(e: impl Into<Option<Node>>, local: &str) -> bool {
    let Some(e) = e.into() else { return false };
    e.kind() == Kind::ElementNode && e.local() == local && vsdx_vsd::is_main(e.space())
}

/// child returns the first direct element child of parent of local
/// name in a Visio main namespace (either spelling), or nil.
pub(crate) fn child(parent: Node, local: &str) -> Option<Node> {
    parent
        .child(vsdx_vsd::NS_MAIN2012, local)
        .or_else(|| parent.child(vsdx_vsd::NS_CORE2011, local))
}

/// units divides Visio parts for the verifier (plan.Units): page and
/// master contents, whose Shapes and Connects hold Shape and Connect
/// units. Every other part has no units and is declared as a whole.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Units {}

impl plan::Units for Units {
    fn describe(&self, e: Node) -> String {
        Units::describe(*self, e)
    }
    fn has_units(&self, doc: Document) -> bool {
        Units::has_units(*self, doc)
    }
    fn is_unit(&self, e: Node) -> bool {
        Units::is_unit(*self, e)
    }
}

/// Units returns the Visio units the verifier compares (plan.Units),
/// for law harnesses that hold plans to the same division
/// (internal/laws).
pub fn units() -> Rc<dyn plan::Units> {
    Rc::new(Units {})
}

impl Units {
    /// HasUnits implements plan.Units: page and master contents parts.
    pub fn has_units(self, d: Document) -> bool {
        let r = d.root();
        is_elem(r, vsdx_vsd::ELEM_PAGE_CONTENTS) || is_elem(r, vsdx_vsd::ELEM_MASTER_CONTENTS)
    }

    /// IsUnit implements plan.Units.
    pub fn is_unit(self, e: impl Into<Option<Node>>) -> bool {
        let Some(e) = e.into() else { return false };
        if e.kind() != Kind::ElementNode || !vsdx_vsd::is_main(e.space()) {
            return false;
        }
        matches!(
            e.local(),
            vsdx_vsd::ELEM_SHAPE
                | vsdx_vsd::ELEM_CONNECT
                | vsdx_vsd::ELEM_SHAPES
                | vsdx_vsd::ELEM_CONNECTS
        )
    }

    /// Describe implements plan.Units.
    pub fn describe(self, e: impl Into<Option<Node>>) -> String {
        let Some(e) = e.into() else {
            return String::new();
        };
        if is_elem(e, vsdx_vsd::ELEM_SHAPE)
            && let Some(id) = e.attr("ID")
        {
            return format!("shape s{id}");
        }
        e.name().to_string()
    }
}

/// Workspace is a plan transaction's view of the drawing.
#[derive(Clone)]
pub struct Workspace {
    pub(crate) tx: RefCell<Option<Rc<plan::Tx>>>,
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
    /// outside is, by page ID, the highest shape ID something outside the
    /// page's part names (namedOutside), None until it is needed.
    pub(crate) outside: RefCell<Option<std::collections::HashMap<u32, u32>>>,
    /// byID is what is named by ID outside the page parts (namedByID).
    pub(crate) by_id: RefCell<Option<IdRefs>>,
    /// pageRefs are the cells that name a page, by the parts the plan has
    /// not changed (scanPageNames).
    pub(crate) page_refs: RefCell<std::collections::HashMap<String, Vec<CellRef>>>,
    /// renames is kept while renaming is set (OnlyRenames).
    pub(crate) renames: RefCell<Option<RenameIndex>>,
    pub(crate) renaming: Cell<bool>,
    /// gone is what the plan deleted, by name (DeadReferences).
    pub(crate) gone: RefCell<GoneRefs>,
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
    /// inputs are the copies input_sheet has parsed, by the node they are
    /// the input of: a tree stays for the life of the process, so asking
    /// again must not make another.
    pub(crate) inputs: RefCell<std::collections::HashMap<Node, Node>>,
    /// grouped are the anchors of the shapes each group the plan made
    /// took in (groupanchor.go), so ungrouping it puts them back where
    /// they stood.
    pub(crate) grouped: RefCell<std::collections::HashMap<Node, Vec<GroupAnchor>>>,
    /// left are the connector ends the plan left where they were though
    /// what they are glued to moved, each with the last reason (leave_end).
    pub(crate) left: RefCell<std::collections::BTreeMap<MovedEnd, &'static str>>,
}

impl plan::Workspace for Workspace {
    fn verify(&self) -> std::result::Result<(), gostd::Error> {
        Workspace::verify(self)
    }
}

/// failing is the workspace of a package the edit layer refused.
#[derive(Clone, Debug)]
pub(crate) struct Failing {
    pub(crate) err: gostd::Error,
}

impl plan::Workspace for Failing {
    fn verify(&self) -> std::result::Result<(), gostd::Error> {
        Failing::verify(self)
    }
}

impl Failing {
    /// Verify returns the error that made opening the package fail.
    pub fn verify(&self) -> std::result::Result<(), gostd::Error> {
        Err(self.err.clone())
    }
}

/// Begin opens the drawing at path as a plan transaction. Chunk E1.
pub fn begin(
    path: &str,
    opts: &[plan::PlanOption],
) -> std::result::Result<Option<Rc<Workspace>>, gostd::Error> {
    let mut ws: Option<Rc<Workspace>> = None;
    let mut open_err: Option<gostd::Error> = None;
    let tx = plan::begin(
        path,
        &mut |pkg: &Rc<opc::Package>| -> Rc<dyn plan::Workspace> {
            match open_workspace(pkg) {
                Ok(w) => {
                    ws = Some(w.clone());
                    w
                }
                Err(e) => {
                    open_err = Some(e.clone());
                    Rc::new(Failing { err: e })
                }
            }
        },
        opts,
    )?;
    if let Some(e) = open_err {
        tx.rollback();
        return Err(e);
    }
    if let Some(w) = &ws {
        *w.tx.borrow_mut() = Some(tx);
    }
    Ok(ws)
}

/// openWorkspace binds an edit workspace to pkg: the edit core over
/// the Visio format and the package structure of doc.Open.
pub(crate) fn open_workspace(
    pkg: &Rc<opc::Package>,
) -> std::result::Result<Rc<Workspace>, gostd::Error> {
    let d = vsdx_doc::open(pkg).map_err(wrap_edit)?;
    let part = d.part.borrow().clone();
    let pages = pages_part_name(pkg, &part)?;
    Ok(Rc::new(Workspace {
        tx: RefCell::default(),
        pkg: pkg.clone(),
        core: ooxml_edit::new(pkg, &vsdx_format()),
        doc: d,
        pages_part: pages,
        shapes: RefCell::default(),
        page_ids: RefCell::default(),
        outside: RefCell::default(),
        gone: RefCell::default(),
        page_refs: RefCell::default(),
        renames: RefCell::default(),
        renaming: Cell::default(),
        by_id: RefCell::default(),
        sheets: RefCell::default(),
        sheet_seen: RefCell::default(),
        texts: RefCell::default(),
        inputs: RefCell::default(),
        grouped: RefCell::default(),
        left: RefCell::default(),
    }))
}

/// pagesPartName returns the pages.xml part of the drawing (the target
/// of the document part's pages relationship), or "" when it has none or
/// its relationships cannot be read (Document::unlisted).
pub(crate) fn pages_part_name(
    pkg: &Rc<opc::Package>,
    doc_part: &str,
) -> std::result::Result<String, gostd::Error> {
    let rels = match pkg.rels(doc_part) {
        Ok(rels) => rels,
        Err(e) if e.is(&opc::err_limit()) => {
            return Err(gostd::errorf!(wrap e; "vsdx edit: document relationships: {e}"));
        }
        Err(_) => return Ok(String::new()),
    };
    for rel in rels.all() {
        if rel.external() || !ooxml_ctypes::is(&rel.type_, ooxml_ctypes::REL_PAGES) {
            continue;
        }
        let Ok(part) = rels.target_part(&rel) else {
            continue;
        };
        return Ok(part);
    }
    Ok(String::new())
}

impl Workspace {
    /// PagesPart returns the name of the pages part: the target of the
    /// document part's pages relationship, whatever it is called, or ""
    /// when there is none.
    pub fn pages_part(&self) -> &str {
        &self.pages_part
    }

    /// Tx returns the plan transaction the workspace belongs to: it writes
    /// the working copy through plan.Tx (Commit, CommitTo, Finish*).
    pub fn tx(&self) -> Option<Rc<plan::Tx>> {
        self.tx.borrow().clone()
    }

    /// Doc returns the drawing as the workspace keeps it: the document
    /// opened with the workspace, whose page list the page operations keep
    /// current (page.add, page.rename, page.delete, page.reorder,
    /// page.set), so a page an earlier operation of the plan added is in
    /// it. doc.Open of Package reads the parts as they were opened and
    /// lacks such a page. Callers must not modify it.
    pub fn doc(&self) -> Rc<vsdx_doc::Document> {
        self.doc.clone()
    }

    /// Package returns the transaction's working copy.
    pub fn package(&self) -> Rc<opc::Package> {
        self.pkg.clone()
    }

    /// Core returns the edit core's workspace: unit placement and the
    /// declared write set behind the shape writes.
    pub fn core(&self) -> Rc<ooxml_edit::Workspace> {
        self.core.clone()
    }

    /// Parse parses frag, new elements in the Visio vocabulary written with
    /// no prefix, to insert at or under element at. They are in at's Visio
    /// namespace whatever the default namespace is there, and Insert gives
    /// them the prefix the part uses for it.
    pub fn parse(&self, at: Node, frag: &[u8]) -> std::result::Result<Vec<Node>, gostd::Error> {
        let ns = [(String::new(), vsdx_vsd::NS_MAIN2012.to_string())];
        self.core.parse(at, frag, &ns.into())
    }

    /// Verify checks the working copy against the declared write set (the
    /// plan.Workspace interface). Chunk E1.
    pub fn verify(&self) -> std::result::Result<(), gostd::Error> {
        self.core.verify()
    }

    /// pageTree resolves a parsed page address to its entry and the working
    /// tree of its part (Part.Tree() of the working copy).
    pub(crate) fn page_tree(
        &self,
        a: &vsdx_vsd::Address,
    ) -> std::result::Result<(vsdx_doc::PageEntry, String, Document), gostd::Error> {
        let mut entry = None;
        let mut depth = 0;
        for p in self.doc.pages.borrow().iter() {
            if p.id != a.container {
                continue;
            }
            depth += 1;
            if depth == a.page_dup {
                entry = Some(p.clone());
                break;
            }
        }
        let Some(entry) = entry else {
            return Err(not_found_at(&vsdx_vsd::page_id(a.container, a.page_dup)));
        };
        let target = vsdx_vsd::page_id(entry.id, depth);
        if entry.part.is_empty() {
            return Err(unreadable(&target, "it has no part"));
        }
        let d = match self.core.tree(&entry.part) {
            Ok(d) => d,
            Err(e) => return Err(unreadable(&target, &e.to_string())),
        };
        if !is_elem(d.root(), vsdx_vsd::ELEM_PAGE_CONTENTS) {
            return Err(unreadable(
                &target,
                &format!("it is not a {} part", vsdx_vsd::ELEM_PAGE_CONTENTS),
            ));
        }
        let part = entry.part.clone();
        Ok((entry, part, d))
    }
}

/// A shape of a page an operation addressed (Workspace::page_shape).
pub(crate) struct PageShape {
    pub(crate) a: vsdx_vsd::Address,
    /// The page's part and the root of its working tree.
    pub(crate) part: String,
    pub(crate) root: Node,
    pub(crate) idx: Rc<ShapeIndex>,
    pub(crate) node: Node,
}

impl Workspace {
    /// The part of a parsed page address and the root of its tree
    /// (page_tree).
    pub(crate) fn page_root(
        &self,
        a: &vsdx_vsd::Address,
    ) -> std::result::Result<(String, Node), gostd::Error> {
        let (_, part, d) = self.page_tree(a)?;
        match d.root() {
            Some(root) => Ok((part, root)),
            None => Err(unreadable(
                &vsdx_vsd::page_id(a.container, a.page_dup),
                "it has no root element",
            )),
        }
    }

    /// Resolves the address of a shape on a page; a shape the page does
    /// not have is an ErrNotFound error.
    pub(crate) fn page_shape(&self, shape: &str) -> std::result::Result<PageShape, gostd::Error> {
        let a = want_page_shape(shape)?;
        let (part, root) = self.page_root(&page_of(&a))?;
        let Some(node) = self.shape_in(&part, root, a.shape, a.dup) else {
            return Err(not_found_at(shape));
        };
        let idx = self.shape_index_for(&part, root);
        Ok(PageShape {
            a,
            part,
            root,
            idx,
            node,
        })
    }

    /// shape_in returns the dup-th (1-based) shape with stored ID id of the
    /// page part whose working tree is root, in document order, a group
    /// before its children: what a walk of the page finds, from the page's
    /// shape index, so looking up every shape of a page costs one walk.
    pub fn shape_in(&self, part: &str, root: Node, id: u32, dup: i64) -> Option<Node> {
        let idx = self.shape_index_for(part, root);
        let found = idx.find(id, dup);
        debug_assert!(
            !idx.is_small() || found == find_shape(root, id, dup),
            "{part}: the index and the page differ at s{id}~{dup}"
        );
        found
    }

    /// is_small_page reports whether debug builds check what the index
    /// gives for the page against a walk.
    pub fn is_small_page(&self, part: &str, root: Node) -> bool {
        self.shape_index_for(part, root).is_small()
    }

    /// index_fault says how a cached shape index differs from one built
    /// from its page now, None when none does. It is a check for debug
    /// builds: it walks each page it compares, and only small ones.
    pub fn index_fault(&self) -> Option<String> {
        self.shapes
            .borrow()
            .iter()
            .filter(|(_, idx)| idx.is_small())
            .find_map(|(part, idx)| {
                let now = ShapeIndex::empty(idx.root, None);
                now.add_tree(idx.root);
                let what = if idx.by_id != now.by_id {
                    "shapes"
                } else if idx.deleted != now.deleted {
                    "deleted shapes"
                } else if idx.lasts != now.lasts {
                    "last shapes"
                } else {
                    return None;
                };
                Some(format!(
                    "{part}: the index holds other {what} than the page"
                ))
            })
    }

    /// Drops the cached shape index of part: the next lookup rebuilds it.
    pub(crate) fn drop_index(&self, part: &str) {
        self.shapes.borrow_mut().remove(part);
    }
}

/// shapeID reads a Shape element's ID attribute as stored.
pub(crate) fn shape_id(e: Node) -> Option<u32> {
    let v = e.attr("ID")?;
    gostd::strconv::parse_uint(&v, 10, 32)
        .ok()
        .map(|u| u as u32)
}

/// findShape returns the dup-th (1-based) shape with stored ID id in
/// root's tree, in document order (a group before its children), or
/// nil. It walks the whole tree iteratively (tree.Node.Walk), so a write
/// looks shapes up with Workspace::shape_in, which this checks; a
/// deleted shape (vsd.Deleted) and its subtree are not shapes.
pub(crate) fn find_shape(root: Node, id: u32, dup: i64) -> Option<Node> {
    let mut found = None;
    let mut seen = 0;
    root.walk(&mut |n| {
        if found.is_some() {
            return false;
        }
        if is_elem(n, vsdx_vsd::ELEM_SHAPE) {
            if vsdx_vsd::deleted(n) {
                return false;
            }
            if shape_id(n) == Some(id) {
                seen += 1;
                if seen == dup {
                    found = Some(n);
                }
            }
        }
        true
    });
    found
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
        let cached = self.shapes.borrow().get(part).cloned();
        if let Some(idx) = cached
            && idx.root == root
        {
            return idx;
        }
        let idx = Rc::new(ShapeIndex::empty(root, Some(self.page_ids_for(part))));
        idx.add_tree(root);
        self.shapes
            .borrow_mut()
            .insert(part.to_string(), idx.clone());
        idx
    }
}

/// The most different IDs on a page whose index debug builds check
/// against a walk: small, so that checking every lookup stays cheap.
const CHECKED_IDS: usize = 200;

impl ShapeIndex {
    /// An index of the page tree root with no shape recorded.
    fn empty(root: Node, ids: Option<Rc<PageIDs>>) -> ShapeIndex {
        ShapeIndex {
            root,
            ids,
            largest: Cell::default(),
            seen: Cell::default(),
            by_id: RefCell::default(),
            deleted: RefCell::default(),
            lasts: RefCell::default(),
        }
    }

    /// Whether the page is one debug builds check (CHECKED_IDS).
    fn is_small(&self) -> bool {
        self.by_id.borrow().len() <= CHECKED_IDS
    }

    /// addTree records every shape of the subtree at n in the index, in
    /// document order (idx.add), leaving out deleted shapes and their
    /// subtrees (idx.addDeleted).
    pub(crate) fn add_tree(&self, n: Node) {
        n.walk(&mut |e| {
            if is_elem(e, vsdx_vsd::ELEM_SHAPE) {
                if vsdx_vsd::deleted(e) {
                    self.add_deleted(e);
                    return false;
                }
                self.add(e);
            }
            true
        });
    }

    /// addDeleted records the IDs of the deleted shape n and of every shape
    /// under it as IDs a new shape must not take; none of them is a shape
    /// of the index.
    pub(crate) fn add_deleted(&self, n: Node) {
        n.walk(&mut |e| {
            if is_elem(e, vsdx_vsd::ELEM_SHAPE)
                && let Some(id) = shape_id(e)
            {
                self.deleted.borrow_mut().insert(id, true);
            }
            true
        });
    }

    /// add records shape n in the index: its stored ID (in document
    /// order, as the walk and the inserts visit shapes, and as held in the
    /// page's ID record) and as the last shape of its Shapes parent.
    pub(crate) fn add(&self, n: Node) {
        if let Some(id) = shape_id(n) {
            self.by_id.borrow_mut().entry(id).or_default().push(n);
            if let Some(ids) = &self.ids {
                ids.hold(id);
            }
            if !self.seen.get() || id > self.largest.get() {
                self.largest.set(id);
                self.seen.set(true);
            }
        }
        if let Some(p) = n.parent()
            && is_elem(p, vsdx_vsd::ELEM_SHAPES)
        {
            self.lasts.borrow_mut().insert(p, n);
        }
    }

    /// find returns the dup-th (1-based) shape with stored ID id, or nil.
    pub(crate) fn find(&self, id: u32, dup: i64) -> Option<Node> {
        if dup < 1 {
            return None;
        }
        self.by_id
            .borrow()
            .get(&id)?
            .get(usize::try_from(dup - 1).ok()?)
            .copied()
    }
}

impl ShapeIndex {
    /// The duplicate number of shape n among the shapes with stored ID id
    /// (1 when it is not one of them).
    pub(crate) fn dup_of(&self, id: u32, n: Node) -> i64 {
        self.by_id
            .borrow()
            .get(&id)
            .and_then(|l| l.iter().position(|&x| x == n))
            .map_or(1, |i| i as i64 + 1)
    }
}

impl Workspace {
    /// ShapeAddr returns the address of shape n of the page that holds the
    /// address at: its stored ID and its duplicate number, so a shape whose
    /// ID the page repeats is named as read names it.
    pub fn shape_addr(
        &self,
        at: &vsdx_vsd::Address,
        n: Node,
    ) -> std::result::Result<String, gostd::Error> {
        let (part, root) = self.page_root(&page_of(at))?;
        let page = vsdx_vsd::page_id(at.container, at.page_dup);
        let Some(id) = shape_id(n) else {
            return Err(gostd::errorf!(
                "vsdx edit: a shape of {page} has no readable ID"
            ));
        };
        let dup = self.shape_index_for(&part, root).dup_of(id, n);
        Ok(vsdx_vsd::shape_id(&page, id, dup))
    }
}

gostd::sentinel! {
    /// ErrIDSpace is returned when a page has no shape ID left for a new
    /// shape: a live shape already holds the largest ID (4294967295) or
    /// the run of new IDs would pass it.
    pub fn err_id_space = "vsdx edit: the page's shape IDs are used up"
}

/// runAbove returns the first of n consecutive shape IDs from one more
/// than top (1 when have is false), moved past any ID in deleted so no
/// new ID repeats one a deleted shape holds. It is ErrIDSpace when the
/// run would pass 4294967295.
pub(crate) fn run_above(
    top: u32,
    have: bool,
    deleted: &std::collections::BTreeMap<u32, bool>,
    n: i64,
) -> std::result::Result<u32, gostd::Error> {
    if n < 1 {
        return Err(gostd::errorf!("vsdx edit: a run of {n} shape IDs"));
    }
    let mut start: u64 = if have { u64::from(top) + 1 } else { 1 };
    loop {
        let end = start + n as u64 - 1;
        if end > u64::from(u32::MAX) {
            return Err(err_id_space());
        }
        // The highest deleted ID in the run moves it past all of them.
        match deleted.range(start as u32..=end as u32).next_back() {
            Some((&id, _)) => start = u64::from(id) + 1,
            None => return Ok(start as u32),
        }
    }
}

impl Workspace {
    /// ensureChild makes sure container has a child of local name through
    /// the edit core, declaring container as a container when the child is
    /// new (its list of child units grows), and returns it. A container
    /// written in the empty-element form (a page part that is only
    /// <PageContents .../>) needs nothing more: plan.Verify compares a
    /// declared container's tags in the open form, so <X/> turning into
    /// <X>...</X> is no change of its own content.
    pub(crate) fn ensure_child(
        &self,
        part: &str,
        label: &str,
        container: Node,
        local: &str,
    ) -> std::result::Result<Node, gostd::Error> {
        let h = self.core.peek(part, label, &[container]);
        let new_child = child(container, local).is_none();
        h.ensure(
            &ooxml_edit::Path::default(),
            &vsdx_ns().name(local.to_string()),
        )?;
        let Some(c) = child(container, local) else {
            return Err(gostd::errorf!("vsdx edit: {label} has no {local}"));
        };
        if new_child {
            self.core.declare_container(part, container);
        }
        Ok(c)
    }

    /// NextShapeID returns the next free shape ID of a page: one more than
    /// the highest ID among all its shapes, nested ones included (notes §9:
    /// duplicate IDs make Visio repair the file), and every ID the page
    /// names or held earlier in the transaction (ruling D11; shapeIndex.next).
    /// Chunk E1.
    pub fn next_shape_id(&self, page: &str) -> std::result::Result<u32, gostd::Error> {
        self.next_shape_ids(page, 1)
    }

    /// NextShapeIDs returns the first of need consecutive free shape IDs of
    /// a page, as NextShapeID gives one: the IDs of a shape and the shapes
    /// nested in it, which InsertShape then inserts.
    pub fn next_shape_ids(&self, page: &str, need: i64) -> std::result::Result<u32, gostd::Error> {
        let a = want_page(page)?;
        let (part, root) = self.page_root(&a)?;
        self.next_ids(&self.shape_index_for(&part, root), &a, need)
    }

    /// InsertShape inserts a Shape element (emit's bytes) as the last child
    /// of the page's Shapes, or of the group's Shapes when parent is a group
    /// address, creating the Shapes element through the core when absent,
    /// and declares the page part changed. It returns the new address.
    /// Chunk E1.
    pub fn insert_shape(
        &self,
        page: &str,
        parent: &str,
        frag: &[u8],
    ) -> std::result::Result<String, gostd::Error> {
        let a = want_page(page)?;
        let (part, root) = self.page_root(&a)?;
        let idx = self.shape_index_for(&part, root);
        let page_addr = vsdx_vsd::page_id(a.container, a.page_dup);
        let mut container = root;
        let mut label = page_addr.as_str();
        if !parent.is_empty() {
            let p = vsdx_vsd::parse(parent).map_err(wrap_edit)?;
            if p.kind != vsdx_vsd::KIND_SHAPE || p.in_master {
                return Err(gostd::errorf!(
                    "vsdx edit: {parent}: want a shape address (page0/s3)"
                ));
            }
            if p.container != a.container || p.page_dup != a.page_dup {
                return Err(gostd::errorf!("vsdx edit: {parent}: not on {label}"));
            }
            let Some(g) = idx.find(p.shape, p.dup) else {
                return Err(not_found_at(parent));
            };
            if g.attr("Type").as_deref() != Some(vsdx_vsd::SHAPE_TYPE_GROUP) {
                return Err(gostd::errorf!("vsdx edit: {parent}: not a group"));
            }
            container = g;
            label = parent;
        }
        let nodes = self
            .parse(container, frag)
            .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: fragment: {e}"))?;
        let u = match nodes[..] {
            [u] if is_elem(u, vsdx_vsd::ELEM_SHAPE) => u,
            _ => {
                return Err(gostd::errorf!(
                    "vsdx edit: fragment is not a single Shape element"
                ));
            }
        };
        let id = self.next_ids(&idx, &a, shapes_of(u).len() as i64)?;
        let shapes = self.ensure_child(&part, label, container, vsdx_vsd::ELEM_SHAPES)?;
        let pos = self.shapes_pos(&idx, shapes)?;
        self.core
            .insert(&part, pos, u, &[node_attr(u, "ID", id.to_string())])?;
        // The inserted shape, and any shape nested in its fragment, are
        // in the page now: record them (and their IDs) so the next lookup
        // or next ID is the same one a walk of the page would give.
        idx.add_tree(u);
        Ok(vsdx_vsd::shape_id(&page_addr, id, 1))
    }

    /// shapesPos returns the position for a new shape at the end of the
    /// shape slot of shapes: after the last shape the index already knows
    /// (the last top-level shape, or the last shape of a group), with no
    /// scan of the shapes. A Shapes with no known shape, or with an
    /// element standing after its last known shape (one the schema does
    /// not place, which a scan alone can place against), goes through
    /// the core's SlotEnd as before.
    pub(crate) fn shapes_pos(
        &self,
        idx: &ShapeIndex,
        shapes: Node,
    ) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        let last = idx.lasts.borrow().get(&shapes).copied();
        if let Some(last) = last
            && last.parent() == Some(shapes)
        {
            let mut trailing = false;
            let mut s = last.next_sibling();
            while let Some(n) = s {
                if n.kind() == Kind::ElementNode {
                    trailing = true;
                    break;
                }
                s = n.next_sibling();
            }
            if !trailing {
                return Ok(ooxml_edit::after(last, None));
            }
        }
        self.core.slot_end(
            shapes,
            "v:Shapes",
            &vsdx_ns().name(vsdx_vsd::ELEM_SHAPE),
            true,
            None,
            None,
        )
    }

    /// InsertConnects appends Connect rows to the page's Connects, creating
    /// it after Shapes when absent. Chunk E1.
    pub fn insert_connects(
        &self,
        page: &str,
        frags: &[Vec<u8>],
    ) -> std::result::Result<(), gostd::Error> {
        let a = want_page(page)?;
        let (part, root) = self.page_root(&a)?;
        let label = vsdx_vsd::page_id(a.container, a.page_dup);
        let mut nodes = Vec::with_capacity(frags.len());
        for (i, f) in frags.iter().enumerate() {
            let parsed = self
                .parse(root, f)
                .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: fragment {i}: {e}"))?;
            match parsed[..] {
                [n] if is_elem(n, vsdx_vsd::ELEM_CONNECT) => nodes.push(n),
                _ => {
                    return Err(gostd::errorf!(
                        "vsdx edit: fragment {i} is not a single Connect element"
                    ));
                }
            }
        }
        if nodes.is_empty() {
            return Ok(());
        }
        let connects = self.ensure_child(&part, &label, root, vsdx_vsd::ELEM_CONNECTS)?;
        for (i, &n) in nodes.iter().enumerate() {
            let pos = self.connect_pos(connects, &nodes, i as i64)?;
            self.core.insert(&part, pos, n, &[])?;
        }
        Ok(())
    }

    /// connectPos returns the position for the i-th new Connect in connects:
    /// the end of the Connect slot for the first, right after the previous
    /// new Connect for the rest.
    pub(crate) fn connect_pos(
        &self,
        connects: Node,
        nodes: &[Node],
        i: i64,
    ) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        if i == 0 {
            return self.core.slot_end(
                connects,
                "v:Connects",
                &vsdx_ns().name(vsdx_vsd::ELEM_CONNECT),
                true,
                None,
                None,
            );
        }
        Ok(ooxml_edit::after(nodes[i as usize - 1], None))
    }

    /// SetText replaces a shape's own Text and its Character and Paragraph
    /// sections with emit.TextXML's bytes (sections placed by the
    /// corpus-derived child order). Chunk E1.
    pub fn set_text(
        &self,
        shape: &str,
        sections: &[u8],
        text: &[u8],
    ) -> std::result::Result<(), gostd::Error> {
        let (part, shape_node) = self.text_shape(shape)?;
        let mut section_nodes: Vec<Node> = Vec::new();
        if !gostd::strings::trim_space(&String::from_utf8_lossy(sections)).is_empty() {
            let parsed = self
                .parse(shape_node, sections)
                .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: sections: {e}"))?;
            for n in parsed {
                if !is_elem(n, vsdx_vsd::ELEM_SECTION) {
                    return Err(gostd::errorf!(
                        "vsdx edit: sections fragment holds something other than Section elements"
                    ));
                }
                section_nodes.push(n);
            }
        }
        let text_node = self.parse_text(shape_node, text)?;
        self.note_text(&part, shape_node);
        let h = self.core.target(&part, shape, &[shape_node]);
        h.remove_children(&ooxml_edit::Path::default(), &mut |c| {
            !is_elem(c, vsdx_vsd::ELEM_TEXT) && is_text_part(c)
        })?;
        for (i, &n) in section_nodes.iter().enumerate() {
            let pos = if i == 0 {
                self.core.slot_end(
                    shape_node,
                    "v:Shape",
                    &vsdx_ns().name(vsdx_vsd::ELEM_SECTION),
                    false,
                    None,
                    None,
                )?
            } else {
                ooxml_edit::after(section_nodes[i - 1], None)
            };
            self.core.insert(&part, pos, n, &[])?;
        }
        self.put_text(&part, &h, shape_node, text_node)
    }

    /// SetCells sets shape-level or page-sheet cells (name, V, U, F; an
    /// empty F removes the formula) on the addressed shape or page sheet,
    /// creating Cell elements in child order. Chunk E1.
    pub fn set_cells(&self, at: &str, cells: &[EditCell]) -> std::result::Result<(), gostd::Error> {
        if cells.is_empty() {
            return Ok(());
        }
        if cells.iter().any(|c| c.n.is_empty()) {
            return Err(gostd::errorf!("vsdx edit: a cell has no name"));
        }
        let a = vsdx_vsd::parse(at).map_err(wrap_edit)?;
        match a.kind {
            vsdx_vsd::KIND_PAGE => self.set_page_sheet_cells(at, &a, cells),
            vsdx_vsd::KIND_SHAPE => self.set_shape_cells(at, &a, cells),
            _ => Err(gostd::errorf!(
                "vsdx edit: {at}: want a page or shape address (page0, page0/s5)"
            )),
        }
    }

    /// setShapeCells writes cells into the direct Cell children of a shape.
    pub(crate) fn set_shape_cells(
        &self,
        at: &str,
        a: &vsdx_vsd::Address,
        cells: &[EditCell],
    ) -> std::result::Result<(), gostd::Error> {
        if a.in_master {
            return Err(gostd::errorf!(
                "vsdx edit: {at}: want a page shape address (page0/s5)"
            ));
        }
        let (part, root) = self.page_root(&page_of(a))?;
        let Some(shape_node) = self.shape_in(&part, root, a.shape, a.dup) else {
            return Err(not_found_at(at));
        };
        let h = self.cell_target(&part, at, shape_node);
        write_cells(&h, shape_node, cells)
    }

    /// setPageSheetCells writes cells into the PageSheet of a page in
    /// pages.xml (declared as a whole: it has no units).
    pub(crate) fn set_page_sheet_cells(
        &self,
        at: &str,
        a: &vsdx_vsd::Address,
        cells: &[EditCell],
    ) -> std::result::Result<(), gostd::Error> {
        if a.in_master || self.pages_part.is_empty() {
            return Err(not_found_at(at));
        }
        let part = &self.pages_part;
        let d = match self.core.tree(part) {
            Ok(d) => d,
            Err(e) => return Err(unreadable(at, &e.to_string())),
        };
        let root = d.root();
        let Some(sheet) = root.and_then(|r| find_page_sheet(r, a.container, a.page_dup)) else {
            return Err(not_found_at(at));
        };
        let h = self.cell_target(part, at, sheet);
        write_cells(&h, sheet, cells)
    }
}

/// findPageSheet returns the PageSheet element of the pageDup-th Page
/// with stored ID id in the pages.xml tree (the root's Page children,
/// in stored order), or nil.
pub(crate) fn find_page_sheet(root: Node, id: u32, dup: i64) -> Option<Node> {
    find_page_elem(root, id, dup).and_then(|p| child(p, vsdx_vsd::ELEM_PAGE_SHEET))
}

/// writeCells sets cells on h's element el: an existing direct Cell
/// with the name gets V, U and F (an empty U or F removes the
/// attribute), a new one is appended at the end of the Cell slot in
/// child order. An Inherits or Drop cell removes the cell of its name
/// this plan created; otherwise an Inherits cell is written as any
/// other, and a Drop cell writes nothing.
pub(crate) fn write_cells(
    h: &ooxml_edit::Handle,
    el: Node,
    cells: &[EditCell],
) -> std::result::Result<(), gostd::Error> {
    for c in cells {
        let existing = find_cell(el, &c.n);
        if c.inherits || c.drop {
            if let Some(e) = existing
                && h.created(e)
            {
                h.remove_node(e)
                    .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: cell {}: {e}", c.n))?;
                continue;
            }
            if c.drop {
                continue;
            }
        }
        let Some(existing) = existing else {
            let mut attrs = vec![
                ["N".to_string(), c.n.clone()],
                ["V".to_string(), c.v.clone()],
            ];
            if !c.u.is_empty() {
                attrs.push(["U".to_string(), c.u.clone()]);
            }
            if !c.f.is_empty() {
                attrs.push(["F".to_string(), c.f.clone()]);
            }
            h.append_each(
                &ooxml_edit::Path::default(),
                &vsdx_ns().name(vsdx_vsd::ELEM_CELL),
                &attrs,
            )
            .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: cell {}: {e}", c.n))?;
            continue;
        };
        h.set_node_attr(existing, "V", &c.v)?;
        set_or_remove(h, existing, "U", &c.u)?;
        set_or_remove(h, existing, "F", &c.f)?;
    }
    Ok(())
}

/// setOrRemove sets attribute name on e to value, removing it when
/// value is "".
pub(crate) fn set_or_remove(
    h: &ooxml_edit::Handle,
    e: impl Into<Option<Node>>,
    name: &str,
    value: &str,
) -> std::result::Result<(), gostd::Error> {
    if value.is_empty() {
        return h.remove_node_attr(e, name);
    }
    h.set_node_attr(e, name, value)
}

/// findCell returns the first direct Cell child of el with N equal to
/// name, or nil.
pub(crate) fn find_cell(el: Node, name: &str) -> Option<Node> {
    el.elements_seq()
        .find(|&c| is_elem(c, vsdx_vsd::ELEM_CELL) && c.attr("N").as_deref().unwrap_or("") == name)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_above_skips_deleted() {
        let run = |top: u32, have: bool, deleted: &[u32], n: i64| {
            run_above(
                top,
                have,
                &deleted.iter().map(|&id| (id, true)).collect(),
                n,
            )
        };
        assert_eq!(run(0, false, &[], 1).unwrap(), 1);
        assert_eq!(run(5, true, &[], 3).unwrap(), 6);
        assert_eq!(run(5, true, &[6, 8], 2).unwrap(), 9);
        assert_eq!(run(5, true, &[6, 9], 2).unwrap(), 7);
        assert_eq!(run(5, true, &[u32::MAX], 1).unwrap(), 6);
        assert_eq!(run(u32::MAX - 1, true, &[], 1).unwrap(), u32::MAX);
        for (top, deleted, n) in [
            (u32::MAX, &[][..], 1),
            (u32::MAX - 1, &[], 2),
            (u32::MAX - 1, &[u32::MAX], 1),
        ] {
            assert!(run(top, true, deleted, n).unwrap_err().is(&err_id_space()));
        }
        assert_eq!(
            run(5, true, &[], 0).unwrap_err().to_string(),
            "vsdx edit: a run of 0 shape IDs"
        );
    }
}
