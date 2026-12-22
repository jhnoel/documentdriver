use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use vsdx_doc::{Document, PageEntry};
use vsdx_inherit::{Origin, Resolver, Shape};

/// Options select what the builder derives beyond the default view:
/// Sites adds connection sites; Full adds raw cells (and, for a 1-D
/// shape, its box). Origins are derived in every view.
///
/// ReleaseNodes and Checkpoint are chunk RM2's (fields landed by the
/// designer so RM2 adds no field to a file it does not own). With
/// ReleaseNodes set, BuildPage sets every Object.Node to nil once the
/// glue pass is done, so the page tree can be collected before the
/// caller marshals; it is opt-in (read's CLI path sets it), and every
/// other caller (read.XML, edit, the model tests) keeps the nodes.
/// Checkpoint, when not nil, is called with "walk" after the walk and
/// "link" after the glue pass: the memory gate's mark.
#[derive(Clone, Default)]
pub struct Options {
    pub sites: bool,
    pub full: bool,
    /// Draw builds Object.Draw (the geometry sections and the text
    /// block the drawing view draws); read's JSON never needs it.
    pub draw: bool,
    pub release_nodes: bool,
    #[allow(clippy::type_complexity)]
    pub checkpoint: Option<Rc<dyn Fn(&str)>>,
}

/// BuildPage builds the model of page e of d. The page's contents are
/// parsed once and walked iteratively (a stack of group frames, so the
/// depth is the tokenizer's cap, never the Go stack); each shape is
/// indexed once and resolved through r. An object the builder cannot
/// model is kept with Kind other and an omission; it never fails the
/// page. Chunk M1 (walk, kinds, addresses, z, the placed map); the
/// per-object values are M2a to M2c, M3, M5 to M7; glue is M4.
pub fn build_page(
    d: Option<&Rc<Document>>,
    r: &Rc<Resolver>,
    e: Option<&PageEntry>,
    o: &Options,
) -> Result<Rc<Page>, gostd::Error> {
    let Some(d) = d else {
        gostd::bail!("vsdx: no document");
    };
    let Some(e) = e else {
        gostd::bail!("vsdx: no page");
    };
    let p = Page::default();
    page_facts(&p, d, r, e);
    let contents = d.page_contents(Some(e))?;
    build_on(&p, d, r, contents, &e.part, e.page_sheet, o)?;
    Ok(Rc::new(p))
}

/// BuildMaster builds the model of master m, read only, as BuildPage.
/// The master is shown in the frame of its own PageSheet (chunk NW):
/// masterFacts sets its page height from that sheet, and a master
/// without PageHeight leaves box, from and to out, with a note.
/// Chunk M1; the frame is NW.
pub fn build_master(
    d: Option<&Rc<Document>>,
    r: &Rc<Resolver>,
    m: Option<&vsdx_doc::MasterEntry>,
    o: &Options,
) -> Result<Rc<Page>, gostd::Error> {
    let Some(d) = d else {
        gostd::bail!("vsdx: no document");
    };
    let Some(m) = m else {
        gostd::bail!("vsdx: no master");
    };
    let p = Page {
        id: RefCell::new(vsdx_vsd::master_id(m.id)),
        name: RefCell::new(m.name.clone()),
        name_u: RefCell::new(m.name_u.clone()),
        ..Page::default()
    };
    let has_height = master_facts(&p, r, m);
    let contents = d.master_contents(m.id)?;
    build_on(&p, d, r, contents, &m.part, m.page_sheet, o)?;
    if !has_height {
        for obj in p.objects.borrow().iter() {
            obj.box_.replace(None);
            obj.from.replace(None);
            obj.to.replace(None);
        }
    }
    Ok(Rc::new(p))
}

/// buildOn is build with pageSheet, the PageSheet of the page or
/// master, as the page context of every shape's theme values
/// (inherit.Shape.Page).
pub(crate) fn build_on(
    p: &Page,
    d: &Document,
    r: &Resolver,
    contents: ooxml_tree::Document,
    part: &str,
    page_sheet: Option<Node>,
    o: &Options,
) -> Result<(), gostd::Error> {
    let Some(root) = contents.root() else {
        gostd::bail!("vsdx: {} has no contents", p.id.borrow());
    };
    let (shapes, connects, _) = direct_children(root);
    let mut w = Walker::new(p, d, r, part, page_sheet, o);
    if !(o.sites || o.full) {
        w.glue = glue_sites(connects);
    }
    push_shapes(&mut w.stack, shapes, "", vsdx_place::page(), 0, false);
    while let Some(fr) = w.stack.pop() {
        w.step(fr);
    }
    if let Some(checkpoint) = &o.checkpoint {
        checkpoint("walk");
    }
    link_connects(p, r, connects, &w.placed, p.h.get());
    drop_unreadable(p);
    off_page(p);
    if o.release_nodes {
        for obj in p.objects.borrow().iter() {
            obj.node.set(None);
        }
    }
    if let Some(checkpoint) = &o.checkpoint {
        checkpoint("link");
    }
    Ok(())
}

/// frame is one shape waiting to be walked, with the address of its
/// group ("" at the top level), the frame of the space it sits in and
/// the master a group instance above it carries.
pub(crate) struct WalkFrame {
    pub(crate) node: Node,
    pub(crate) parent: String,
    pub(crate) f: vsdx_place::Frame,
    pub(crate) master: u32,
    pub(crate) has_master: bool,
}

/// walker walks one page or master contents into its Page. In a
/// VisitPage walk (visit non-nil) it builds no placed map and keeps
/// no objects: each built object goes to visit and is dropped, ids
/// records the stored IDs objects were built for (the Connects notes
/// pass), count is the next object's Z, and stop says visit returned
/// false and the walk must end.
pub(crate) struct Walker<'a> {
    pub(crate) p: &'a Page,
    pub(crate) d: &'a Document,
    pub(crate) r: &'a Resolver,
    /// the address of p
    pub(crate) container: String,
    pub(crate) o: &'a Options,
    pub(crate) seen: HashMap<u32, i64>,
    pub(crate) placed: HashMap<u32, Placed>,
    /// the sites to derive for the glue pass, by shape
    pub(crate) glue: HashMap<u32, BTreeSet<i64>>,
    pub(crate) stack: Vec<WalkFrame>,
    pub(crate) visit: Option<&'a mut dyn FnMut(&Object) -> bool>,
    pub(crate) ids: HashSet<u32>,
    pub(crate) count: i64,
    pub(crate) stop: bool,
    /// the contents part, for picture relationships
    pub(crate) part: String,
    /// media facts by part, read once per walk
    pub(crate) media: HashMap<String, Rc<MediaFacts>>,
    /// the page sheet, every shape's Page
    pub(crate) page: Option<Rc<Shape>>,
    /// text formats scratch, reused for every shape (formatsInto)
    pub(crate) form: vsdx_text::Formats,
    /// distinct Origins seen, shared by equal objects (shareOrigins)
    pub(crate) origins: Vec<Rc<BTreeMap<String, Origin>>>,
}

impl<'a> Walker<'a> {
    /// new returns a walker of contents part into p, whose id is set.
    pub(crate) fn new(
        p: &'a Page,
        d: &'a Document,
        r: &'a Resolver,
        part: &str,
        page_sheet: Option<Node>,
        o: &'a Options,
    ) -> Walker<'a> {
        Walker {
            p,
            d,
            r,
            container: p.id.borrow().clone(),
            o,
            seen: HashMap::new(),
            placed: HashMap::new(),
            glue: HashMap::new(),
            stack: Vec::new(),
            visit: None,
            ids: HashSet::new(),
            count: 0,
            stop: false,
            part: part.into(),
            media: HashMap::new(),
            page: page_context(page_sheet),
            form: vsdx_text::Formats::default(),
            origins: Vec::new(),
        }
    }

    /// step builds the object of one shape frame and pushes its nested
    /// shapes on the stack. A shape with no usable ID is noted and skipped
    /// as an object; its children still walk, in this frame. A deleted
    /// shape (vsd.Deleted: a master sub-shape the instance deleted) is no
    /// object, and nothing under it is walked.
    pub(crate) fn step(&mut self, fr: WalkFrame) {
        let node = fr.node;
        if vsdx_vsd::deleted(node) {
            return;
        }
        let head = read_shape_head(node, fr.master, fr.has_master);
        let s = &*head.s;
        s.page.replace(self.page.clone());
        let (shapes, _, foreign) = direct_children(node);
        let Some(id) = head.id else {
            note(self.p, &self.container, "shape id does not parse");
            push_shapes(&mut self.stack, shapes, "", fr.f, fr.master, fr.has_master);
            return;
        };
        let dup = self.seen.entry(id).or_default();
        *dup += 1;
        let addr = vsdx_vsd::shape_id(&self.container, id, *dup);
        let mut obj = Object {
            id: addr.clone(),
            shape_id: id,
            kind: kind_of(
                &head.typ,
                shapes,
                foreign,
                sheet_cell(s, vsdx_vsd::CELL_BEGIN_X),
            )
            .into(),
            type_: head.typ,
            name: head.name,
            name_u: head.name_u,
            parent: fr.parent,
            z: if self.visit.is_some() {
                self.count
            } else {
                self.p.objects.borrow().len() as i64
            },
            node: Cell::new(Some(node)),
            ..Object::default()
        };
        if s.has_master.get() {
            obj.master = vsdx_vsd::master_id(s.master.get());
            obj.master_name = master_name(self.d, s.master.get());
        }
        if let Some(stored) = head.stored {
            obj.stored_master = vsdx_vsd::master_id(stored);
        }
        let transform = transform_of(self.r, s);
        fill_object(
            &obj,
            self.r,
            s,
            &transform,
            fr.f,
            self.p.h.get(),
            self.o,
            &mut self.form,
        );
        self.share_origins(&obj);
        if obj.kind == PICTURE {
            picture_of(
                &obj,
                self.p,
                self.d,
                self.r,
                s,
                &self.part,
                foreign,
                &mut self.media,
            );
        }
        if let Some((cell, _)) = self.r.cell(
            Some(s),
            &vsdx_sheet::shape_cell(vsdx_vsd::CELL_LAYER_MEMBER),
        ) {
            obj.layers = layer_members(self.p, &cell.v);
        }
        if self.o.full {
            obj.cells = raw_cells(s.sheet.borrow().as_deref());
        }
        let child_frame = match &transform {
            Ok(t) => fr.f.child(t),
            Err(_) => fr.f,
        };
        let (master, has_master) = if s.has_master.get() {
            (s.master.get(), true)
        } else {
            (fr.master, fr.has_master)
        };
        if let Some(visit) = &mut self.visit {
            self.ids.insert(id);
            self.count += 1;
            if !visit(&obj) {
                self.stop = true;
                return;
            }
        } else {
            let obj = Rc::new(obj);
            // placed keeps no indexed sheet: the walk releases the shape's
            // with this step, and link_connects re-indexes on demand only
            // the shapes a Connect names (index_shape of the object's
            // node, with the effective master carried here).
            self.placed.entry(id).or_insert_with(|| Placed {
                glued: match (self.glue.get(&id), &transform) {
                    (Some(want), Ok(t)) => want
                        .iter()
                        .map(|&n| (n, site_at(self.r, s, fr.f, t, self.p.h.get(), n)))
                        .collect(),
                    _ => BTreeMap::new(),
                },
                obj: obj.clone(),
                frame: fr.f,
                master: s.master.get(),
                has_master: s.has_master.get(),
            });
            self.p.objects.borrow_mut().push(obj);
        }
        push_shapes(
            &mut self.stack,
            shapes,
            &addr,
            child_frame,
            master,
            has_master,
        );
    }
}

/// shapeHead is what the walk reads from a shape element's attributes:
/// its stored ID (ok false when it does not parse) and its resolver
/// shape, plus the attributes the object shows. stored and hasStored
/// are the element's own Master attribute (never the master carried
/// from a group instance), for Object.StoredMaster.
#[derive(Default)]
pub(crate) struct ShapeHead {
    pub(crate) id: Option<u32>,
    pub(crate) stored: Option<u32>,
    pub(crate) typ: String,
    pub(crate) name: String,
    pub(crate) name_u: String,
    pub(crate) s: Rc<Shape>,
}

/// readShapeHead builds the shapeHead of one shape element: the shape
/// indexed once, with Master and MasterShape and the style attributes
/// as stored, carrying the master the enclosing group instance carries
/// when the element stores no Master of its own.
pub(crate) fn read_shape_head(node: Node, master: u32, has_master: bool) -> ShapeHead {
    let (sheet, _) = vsdx_sheet::index(node);
    let mut s = Shape {
        sheet: RefCell::new(Some(sheet)),
        master: Cell::new(master),
        has_master: Cell::new(has_master),
        ..Shape::default()
    };
    let mut head = ShapeHead::default();
    let mut style = |i: usize, value: &str| {
        if let Some(u) = parse_id(value) {
            s.styles.get_mut()[i] = u;
            s.has_style.get_mut()[i] = true;
        }
    };
    let mut master_shape = None;
    for (name, value) in node.attrs_seq() {
        match name {
            "ID" => head.id = parse_id(&value),
            "Master" => head.stored = parse_id(&value),
            "MasterShape" => master_shape = parse_id(&value),
            "LineStyle" => style(0, &value),
            "FillStyle" => style(1, &value),
            "TextStyle" => style(2, &value),
            "Type" => head.typ = value.into_owned(),
            "Name" => head.name = value.into_owned(),
            "NameU" => head.name_u = value.into_owned(),
            _ => {}
        }
    }
    if let Some(u) = head.stored {
        s.master.set(u);
        s.has_master.set(true);
    }
    if let Some(u) = master_shape {
        s.master_shape.set(u);
        s.has_m_shape.set(true);
    }
    head.s = Rc::new(s);
    head
}

/// parse_id parses a stored unsigned 32-bit id.
pub(crate) fn parse_id(v: &str) -> Option<u32> {
    gostd::strconv::parse_uint(v, 10, 32).ok().map(|u| u as u32)
}

/// directChildren returns the first Shapes, Connects and ForeignData
/// element children of node (nil when none), in one pass over its
/// element children.
pub(crate) fn direct_children(node: Node) -> (Option<Node>, Option<Node>, Option<Node>) {
    let (mut shapes, mut connects, mut foreign) = (None, None, None);
    for child in node.elements_seq() {
        let first = match child.local() {
            vsdx_vsd::ELEM_SHAPES => &mut shapes,
            vsdx_vsd::ELEM_CONNECTS => &mut connects,
            vsdx_vsd::ELEM_FOREIGN_DATA => &mut foreign,
            _ => continue,
        };
        first.get_or_insert(child);
    }
    (shapes, connects, foreign)
}

/// pushShapes appends frames for the Shape children of shapes to stack
/// in reverse document order, so popping yields them in document order.
/// It walks the sibling links, building no list of a node's children.
pub(crate) fn push_shapes(
    stack: &mut Vec<WalkFrame>,
    shapes: Option<Node>,
    parent: &str,
    f: vsdx_place::Frame,
    master: u32,
    has_master: bool,
) {
    let mut next = shapes.and_then(Node::last_child);
    while let Some(n) = next {
        if n.kind() == ooxml_tree::Kind::ElementNode && n.local() == vsdx_vsd::ELEM_SHAPE {
            stack.push(WalkFrame {
                node: n,
                parent: parent.into(),
                f,
                master,
                has_master,
            });
        }
        next = n.prev_sibling();
    }
}

/// kindOf returns the object kind of a shape with stored type typ, a
/// Shapes child (shapes, nil when none), a ForeignData child (foreign,
/// nil when none) and a stored BeginX cell (begin): a group when it
/// holds shapes, a picture when it is a Foreign image, other when it is
/// a guide or a non-image Foreign, a connector when it stores BeginX,
/// and a shape otherwise.
pub(crate) fn kind_of(
    typ: &str,
    shapes: Option<Node>,
    foreign: Option<Node>,
    begin: bool,
) -> &'static str {
    if typ == vsdx_vsd::SHAPE_TYPE_GROUP || shapes.is_some() {
        return GROUP;
    }
    match typ {
        vsdx_vsd::SHAPE_TYPE_FOREIGN if is_picture(foreign) => PICTURE,
        vsdx_vsd::SHAPE_TYPE_FOREIGN | vsdx_vsd::SHAPE_TYPE_GUIDE => OTHER,
        _ if begin => CONNECTOR,
        _ => SHAPE,
    }
}

/// isPicture reports whether a ForeignData element holds an image: a
/// bitmap or metafile ForeignType with a Rel, as the format notes list
/// the ForeignType values. A nil element, an OLE Object or ink, or an
/// image with no target is not a picture.
pub(crate) fn is_picture(foreign: Option<Node>) -> bool {
    let Some(foreign) = foreign else {
        return false;
    };
    matches!(
        foreign.attr("ForeignType").as_deref(),
        Some("Bitmap" | "Metafile" | "EnhMetaFile")
    ) && foreign
        .elements_seq()
        .any(|c| c.local() == vsdx_vsd::ELEM_REL)
}

/// sheetCell returns the cell at k of s's sheet, or false when s or
/// its sheet is nil.
pub(crate) fn sheet_cell(s: &Shape, name: &'static str) -> bool {
    s.sheet
        .borrow()
        .as_ref()
        .is_some_and(|sheet| sheet.cell(&vsdx_sheet::shape_cell(name)).is_some())
}

/// masterName returns the name of master id in d, "" when d or the
/// master is absent.
pub(crate) fn master_name(d: &Document, id: u32) -> String {
    d.masters
        .borrow()
        .iter()
        .find(|m| m.id == id)
        .map(|m| m.name.clone())
        .unwrap_or_default()
}

/// pageDup returns the 1-based occurrence of e among d.Pages with its
/// ID: 1 for the first, 2 for the next sharing it. An entry that is not
/// one of d.Pages is the first of its ID. An entry equal to one of
/// d.Pages, as its clone is, counts as that entry.
pub(crate) fn page_dup(d: &Document, e: &PageEntry) -> i64 {
    let pages = d.pages.borrow();
    let at = pages
        .iter()
        .position(|have| std::ptr::eq(have, e))
        .or_else(|| pages.iter().position(|have| have == e));
    match at {
        Some(at) => 1 + pages[..at].iter().filter(|have| have.id == e.id).count() as i64,
        None => 1,
    }
}

/// indexShape indexes node once and builds its resolver shape with
/// the master the walk carried (master, hasMaster) as the default,
/// then the Master, MasterShape and style attributes the node stores
/// itself: the same shape readShapeHead builds, without the display
/// attributes the glue pass never reads.
pub(crate) fn index_shape(node: Node, master: u32, has_master: bool) -> Rc<Shape> {
    read_shape_head(node, master, has_master).s
}
