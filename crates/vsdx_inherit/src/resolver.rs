use gostd::strconv::parse_uint;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use vsdx_vsd::Category;

/// Origin is where an effective cell came from, as read --detail full
/// shows it in origins.
pub type Origin = &'static str;

/// Local: the shape stores the cell with its own formula or value.
pub const LOCAL: &str = "local";

/// Inherited: the shape stores the value but its formula is F="Inh";
/// the value is the cached result of the master's or style's formula.
pub const INHERITED: &str = "inherited";

/// Master: the shape does not store the cell; its master shape does.
pub const MASTER: &str = "master";

/// Style: neither stores it; a style sheet on the chain does.
pub const STYLE: &str = "style";

/// MaxStyleDepth bounds a style sheet's parent chain; a longer chain or
/// a cycle stops there and the cell is absent with a note (fixture V3).
pub const MAX_STYLE_DEPTH: usize = 32;

/// Shape is what the resolver needs of one shape: its sheet, its master
/// and master shape IDs as stored, and its own style attributes.
#[derive(Clone, Default)]
pub struct Shape {
    pub sheet: RefCell<Option<Rc<vsdx_sheet::Sheet>>>,
    /// the top-level instance's Master; inherited by its sub-shapes
    pub master: Cell<u32>,
    pub has_master: Cell<bool>,
    pub master_shape: Cell<u32>,
    pub has_m_shape: Cell<bool>,
    /// line, fill, text, by vsd.Category-1
    pub styles: Cell<[u32; 3]>,
    pub has_style: Cell<[bool; 3]>,
    /// Page is the page sheet of the page (or master) the shape is
    /// on, for a theme index cell that stores 65534 (Effective); nil
    /// when the caller does not know it, and such a cell is then not
    /// derived.
    pub page: RefCell<Option<Rc<Shape>>>,
}

impl Shape {
    /// The shape's own sheet.
    pub(crate) fn own_sheet(&self) -> Option<Rc<vsdx_sheet::Sheet>> {
        self.sheet.borrow().clone()
    }

    /// The shape without its own sheet: what lies below its stored cells.
    pub(crate) fn without_sheet(&self) -> Shape {
        Shape {
            sheet: RefCell::new(None),
            ..self.clone()
        }
    }
}

/// Resolver resolves cells against one document. It indexes each master
/// once (map from master shape ID to sheet) and memoises each style's
/// chain, so a page of n shapes resolves in O(n) lookups.
#[derive(Clone, Default)]
pub struct Resolver {
    pub(crate) doc: Option<Rc<vsdx_doc::Document>>,
    pub(crate) masters: RefCell<HashMap<u32, Option<Rc<MasterIndex>>>>,
    pub(crate) styles: RefCell<HashMap<u32, Rc<vsdx_sheet::Sheet>>>,
    /// the style chains walked so far, by STYLE_CATEGORIES index and first id
    pub(crate) chains: RefCell<HashMap<(usize, u32), Rc<StyleChain>>>,
    /// the chain of each category used last: the cells of a shape are
    /// looked up one after another
    pub(crate) last_chain: [LastChain; 3],
    /// the master shape used last, by what master_shape reads of a shape
    pub(crate) last_master: RefCell<Option<(MasterRef, Option<Rc<Shape>>)>>,
    pub(crate) notes: RefCell<Vec<vsdx_doc::Note>>,
}

/// MasterRef is a shape's Master and its MasterShape, if it has one.
pub(crate) type MasterRef = (u32, Option<u32>);

/// LastChain is a style chain and the id it starts from.
pub(crate) type LastChain = RefCell<Option<(u32, Rc<StyleChain>)>>;

/// StyleChain is the sheets of a style chain in the order they are looked
/// in, and why the chain was cut short, "" when it was not.
#[derive(Default)]
pub(crate) struct StyleChain {
    pub(crate) sheets: Vec<Rc<vsdx_sheet::Sheet>>,
    pub(crate) why: String,
}

/// masterIndex is one master's shapes by stored ID, and its top shape
/// (the shape an instance without MasterShape inherits from).
#[derive(Clone, Default)]
pub(crate) struct MasterIndex {
    pub(crate) shapes: HashMap<u32, Rc<Shape>>,
    pub(crate) top: Option<Rc<Shape>>,
}

/// New returns a resolver for d.
pub fn new(d: &Rc<vsdx_doc::Document>) -> Rc<Resolver> {
    Rc::new(Resolver {
        doc: Some(d.clone()),
        ..Default::default()
    })
}

impl Resolver {
    /// Cell returns the effective cell at k for s and its origin, or false
    /// when no sheet on the chain stores it or a Del="1" section or row
    /// blocks it. A master that cannot be read is a note and the chain goes
    /// on to the styles. Chunk H2.
    pub fn cell(
        &self,
        s: Option<&Shape>,
        k: &vsdx_sheet::Key,
    ) -> Option<(vsdx_sheet::SheetCell, Origin)> {
        let at = k.into();
        let category = vsdx_vsd::style_category(&k.section, &k.cell);
        let styled = |id| self.style_cell_(category, id, &at).map(|c| (c, STYLE));
        let Some(s) = s else { return styled(0) };
        if let Some(sh) = s.own_sheet() {
            if sh.deleted(k) {
                return None;
            }
            if let Some(c) = sh.find(&at) {
                let origin = if c.inherited() { INHERITED } else { LOCAL };
                return Some((c, origin));
            }
        }
        let master = self.master_shape(Some(s));
        if let Some(sh) = master.as_ref().and_then(|m| m.own_sheet()) {
            if sh.deleted(k) {
                return None;
            }
            if let Some(c) = sh.find(&at) {
                return Some((c, MASTER));
            }
        }
        styled(style_start(Some(s), master.as_deref(), category)?)
    }
}

/// styleStart returns the style sheet ID a shape's chain of category c
/// starts from: the shape's own style attribute for that category, or
/// its master shape's when the shape has none. Page cells start from
/// style 0. It reports false when neither has a style for c.
pub(crate) fn style_start(s: Option<&Shape>, master: Option<&Shape>, c: Category) -> Option<u32> {
    let i = match c {
        Category::PageCategory => return Some(0),
        Category::NoStyle => return None,
        Category::LineCategory => 0,
        Category::FillCategory => 1,
        Category::TextCategory => 2,
    };
    [s, master]
        .into_iter()
        .flatten()
        .find(|s| s.has_style.get()[i])
        .map(|s| s.styles.get()[i])
}

impl Resolver {
    /// MasterShape returns the master shape s inherits from: s's MasterShape
    /// in its master, or the master's top shape when s has a Master and no
    /// MasterShape. Chunk H2.
    pub fn master_shape(&self, s: Option<&Shape>) -> Option<Rc<Shape>> {
        let s = s.filter(|s| s.has_master.get())?;
        let at = (
            s.master.get(),
            s.has_m_shape.get().then(|| s.master_shape.get()),
        );
        if let Some((last, found)) = &*self.last_master.borrow()
            && *last == at
        {
            return found.clone();
        }
        let idx = self.master(at.0);
        let found = idx.and_then(|idx| match at.1 {
            Some(id) => idx.shapes.get(&id).cloned(),
            None => idx.top.clone(),
        });
        self.last_master.replace(Some((at, found.clone())));
        found
    }

    /// master returns the index of master id, building it on first use and
    /// caching it, failures included, so every lookup of one master costs
    /// one map entry and reports one note at most.
    pub(crate) fn master(&self, id: u32) -> Option<Rc<MasterIndex>> {
        if let Some(idx) = self.masters.borrow().get(&id) {
            return idx.clone();
        }
        let idx = self.build_master(id);
        self.masters.borrow_mut().insert(id, idx.clone());
        idx
    }

    /// buildMaster indexes every shape of master id, including the shapes
    /// nested in its groups, in document order. A master that cannot be
    /// read is one note and a nil index.
    pub(crate) fn build_master(&self, id: u32) -> Option<Rc<MasterIndex>> {
        let doc = self.doc.as_ref()?;
        let contents = match doc.master_contents(id) {
            Ok(contents) => contents,
            Err(err) => {
                let reason = if doc.master(id).is_none() {
                    "no such master".to_string()
                } else {
                    format!("unreadable: {}", vsdx_doc::why(&err))
                };
                self.notes.borrow_mut().push(vsdx_doc::Note {
                    at: vsdx_vsd::master_id(id),
                    reason,
                });
                return None;
            }
        };
        let mut idx = MasterIndex::default();
        let mut stack = Vec::new();
        if let Some(shapes) = contents.root().and_then(shapes_child) {
            push_shapes(&mut stack, shapes);
        }
        while let Some(node) = stack.pop() {
            let (sh, shape_id) = master_shape(node);
            if idx.top.is_none() {
                idx.top = Some(sh.clone());
            }
            if let Some(shape_id) = shape_id {
                idx.shapes.entry(shape_id).or_insert(sh);
            }
            if let Some(nested) = shapes_child(node) {
                push_shapes(&mut stack, nested);
            }
        }
        Some(Rc::new(idx))
    }
}

/// masterShape builds the Shape of one master shape element, with its
/// sheet and its style attributes, and returns its stored ID.
pub(crate) fn master_shape(node: Node) -> (Rc<Shape>, Option<u32>) {
    let sh = Shape::default();
    sh.sheet.replace(Some(vsdx_sheet::index(node).0));
    let mut id = None;
    let (mut styles, mut has) = ([0; 3], [false; 3]);
    for (name, value) in node.attrs_seq() {
        let style = match name {
            "ID" => None,
            "LineStyle" => Some(0),
            "FillStyle" => Some(1),
            "TextStyle" => Some(2),
            _ => continue,
        };
        let Ok(u) = parse_uint(&value, 10, 32) else {
            continue;
        };
        match style {
            None => id = Some(u as u32),
            Some(i) => (styles[i], has[i]) = (u as u32, true),
        }
    }
    sh.styles.set(styles);
    sh.has_style.set(has);
    (Rc::new(sh), id)
}

/// shapesChild returns the first direct Shapes child of node, or nil.
pub(crate) fn shapes_child(node: Node) -> Option<Node> {
    node.elements_seq()
        .find(|child| child.local() == vsdx_vsd::ELEM_SHAPES)
}

/// pushShapes appends the Shape children of shapes to stack in reverse
/// document order, so popping yields them in document order. It walks
/// the sibling links, building no list of a node's children.
pub(crate) fn push_shapes(stack: &mut Vec<Node>, shapes: Node) {
    let mut next = shapes.last_child();
    while let Some(n) = next {
        if n.kind() == ooxml_tree::Kind::ElementNode && n.local() == vsdx_vsd::ELEM_SHAPE {
            stack.push(n);
        }
        next = n.prev_sibling();
    }
}

impl Resolver {
    /// Doc returns the document the resolver reads, for colour and face
    /// resolution by the model.
    pub fn doc(&self) -> Option<Rc<vsdx_doc::Document>> {
        self.doc.clone()
    }

    /// Notes returns what the resolver could not read (a master part, a
    /// style cycle), each once.
    pub fn notes(&self) -> Vec<vsdx_doc::Note> {
        self.notes.borrow().clone()
    }

    /// ShapeCell returns the cell s holds at k through its own sheet or its
    /// master shape, and its origin (Local or Master): the effective cell
    /// when it comes from one of them. A local F="Inh" cell stands for the
    /// master shape's cell under it; a cell only a style holds, or only a
    /// local F="Inh" cell with no master cell under it, reports false.
    /// Text formats read a shape's rows this way (ruling B78).
    pub fn shape_cell(
        &self,
        s: Option<&Shape>,
        k: &vsdx_sheet::Key,
    ) -> Option<(vsdx_sheet::SheetCell, Origin)> {
        let mut found = self.cell(s, k)?;
        if let Some(s) = s
            && found.1 == INHERITED
        {
            found = self.cell(Some(&s.without_sheet()), k)?;
        }
        (found.1 == LOCAL || found.1 == MASTER).then_some(found)
    }

    /// StyleBase returns the shape whose cells are the style chain below s
    /// and its master shape: no sheet and no master, with s's own style
    /// attributes, each one s lacks taken from its master shape (the chain
    /// Cell walks after the master). Text formats show a shape's cells
    /// against it (ruling B78).
    pub fn style_base(&self, s: Option<&Shape>) -> Shape {
        let Some(s) = s else { return Shape::default() };
        let (mut styles, mut has) = (s.styles.get(), s.has_style.get());
        if let Some(ms) = self.master_shape(Some(s)) {
            for i in 0..has.len() {
                if !has[i] && ms.has_style.get()[i] {
                    (styles[i], has[i]) = (ms.styles.get()[i], true);
                }
            }
        }
        Shape {
            styles: Cell::new(styles),
            has_style: Cell::new(has),
            ..Default::default()
        }
    }

    /// StyleCell returns the cell the text style chain stores at k for the
    /// shape whose style chain is base (StyleBase): base's own lookup, and
    /// for a Character or Paragraph row above 0 that no style stores, the
    /// style's row 0, since a style sheet stores only row 0 and Visio
    /// formats a later row with the text style's values (as textBase
    /// writes them). Text formats compare a shape's effective cells with it
    /// (ruling B90).
    pub fn style_cell(
        &self,
        base: Option<&Shape>,
        k: &vsdx_sheet::Key,
    ) -> Option<vsdx_sheet::SheetCell> {
        if let Some((c, _)) = self.cell(base, k) {
            return Some(c);
        }
        if k.row_ix > 0
            && (k.section == vsdx_vsd::SECTION_CHARACTER
                || k.section == vsdx_vsd::SECTION_PARAGRAPH)
        {
            return self
                .cell(
                    base,
                    &vsdx_sheet::Key {
                        row_ix: 0,
                        ..k.clone()
                    },
                )
                .map(|(c, _)| c);
        }
        None
    }
}
