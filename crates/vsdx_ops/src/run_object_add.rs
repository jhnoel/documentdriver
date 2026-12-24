use crate::*;
use gostd::{Error, Result, math, strconv, strings};
use ooxml_tree::{Kind, Node};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use vsdx_edit::EditCell;

type Aliases = BTreeMap<String, String>;
pub(crate) type Located = BTreeMap<String, AddLocated>;
type Outcome = (String, Vec<String>, Vec<String>, String);

/// addConnPt is one connection point of a shape: its row index (IX, the
/// point is IX+1) and its local coordinates in inches, y up.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct AddConnPt {
    pub(crate) ix: i64,
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// addLocated is the frame data of one wanted shape: its transform in
/// its parent space, the frame of that space, its stored type, and its
/// connection points in row order, whether it is 1-D, and its element in
/// the page tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AddLocated {
    pub(crate) t: vsdx_place::Transform,
    pub(crate) f: vsdx_place::Frame,
    pub(crate) ok: bool,
    /// Which transform cell cannot be read, unless ok.
    pub(crate) gap: String,
    pub(crate) typ: String,
    pub(crate) pts: Vec<AddConnPt>,
    pub(crate) one_d: bool,
    pub(crate) node: Option<Node>,
}

/// addGlue is one parsed glue reference: the target shape's address,
/// its stored ID, and the connection point (1-based) when hasPoint holds,
/// 0 until resolve_point finds the point on side.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AddGlue {
    pub(crate) target: String,
    pub(crate) id: u32,
    pub(crate) point: i64,
    pub(crate) side: String,
    pub(crate) has_point: bool,
}

/// addPage is one page's height and written tree, for placement.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AddPage {
    pub(crate) height: f64,
    pub(crate) part: String,
    pub(crate) root: Option<Node>,
}

impl AddPage {
    /// shape is the shape of the page that a names, in its working tree.
    pub(crate) fn shape(&self, ws: &vsdx_edit::Workspace, a: &vsdx_vsd::Address) -> Option<Node> {
        ws.shape_in(&self.part, self.root?, a.shape, a.dup)
    }
}

/// units_scale is how many points one of the plan's units is.
fn units_scale(units: &str) -> f64 {
    if units == "in" {
        vsdx_vsd::POINTS_PER_INCH as f64
    } else {
        1.0
    }
}

/// not_editable is the unreadable_target refusal of the page or master
/// target at field, with what is wrong as its detail.
fn not_editable(field: &str, target: &str, detail: impl Into<String>) -> Error {
    cli::err!(
        cli::CODE_UNREADABLE_TARGET,
        field,
        "{target} cannot be edited safely"
    )
    .with_detail(detail)
    .into()
}

impl ObjectAddSpec {
    /// Run adds one shape or connector and returns its address. It resolves
    /// at through aliases, places the shape with place.Unplace, emits with
    /// emit, inserts through the edit layer, then applies text and fill/line,
    /// and last the hyperlinks and layers (setHyperlinks and
    /// setLayerMembers on the new shape).
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &Aliases,
        units: &str,
        id_src: Rc<dyn ids::Source>,
    ) -> Result<Outcome> {
        let out = if self.kind == "picture" {
            self.run_picture(ws, aliases, units, id_src)?
        } else {
            let out = self.run_add(ws, aliases, units, id_src)?;
            add_extras(ws, self, &out.1, aliases, units)?;
            out
        };
        let Some(first) = out.1.first() else {
            return Ok(out);
        };
        if let Some(links) = &self.hyperlinks {
            set_hyperlinks(ws, first, links, aliases)?;
        }
        if let Some(layers) = &self.layers {
            set_layer_members(ws, first, layers, aliases)?;
        }
        Ok(out)
    }

    /// runAdd adds the shape or connector of s (everything but its line
    /// ends and shadow, which addExtras writes on the new shape).
    pub(crate) fn run_add(
        &self,
        ws: &vsdx_edit::Workspace,
        aliases: &Aliases,
        units: &str,
        _id_src: Rc<dyn ids::Source>,
    ) -> Result<Outcome> {
        let scale = units_scale(units);
        let at = add_addr(&self.at, aliases, "at")?;
        let a = vsdx_vsd::parse(&at).map_err(|e| cli::err!(cli::CODE_NOT_FOUND, "at", "{e}"))?;
        if a.in_master {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{at} names a master shape; masters are read only"
            )
            .into());
        }
        let (page_addr, parent) = match a.kind {
            vsdx_vsd::KIND_PAGE => (at.clone(), String::new()),
            vsdx_vsd::KIND_SHAPE => (vsdx_vsd::page_id(a.container, a.page_dup), at.clone()),
            _ => {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    "at",
                    "{at}: want a page or group address"
                )
                .into());
            }
        };
        let d = vsdx_doc::open(&ws.package())?;
        let r = vsdx_inherit::new(&d);
        let mut master_id = 0;
        let mut master_entry = vsdx_doc::MasterEntry::default();
        let (mut loc_x, mut loc_y) = (0.0, 0.0);
        let mut master_1d = false;
        if !self.master.is_empty() {
            let raw = add_addr(&self.master, aliases, "master")?;
            (master_id, master_entry) = add_master(&d, &raw)?;
            master_1d = add_master_is1_d(&r, master_id)?;
            let refuse = |field: &str, want: &str| -> Result<Outcome> {
                let kind = if master_1d { "1-D" } else { "2-D" };
                Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    field,
                    "{} is a {kind} master: give {want}",
                    vsdx_vsd::master_id(master_id)
                )
                .into())
            };
            let (has_box, has_pin) = (
                self.box_.as_deref().is_some(),
                self.pin.as_deref().is_some(),
            );
            if master_1d {
                // A 1-D master takes from/to or glue, never box
                // or pin; the rules cannot refuse box or pin
                // before the document is open (chunk CC3).
                if has_box {
                    return refuse("box", "from and to");
                }
                if has_pin {
                    return refuse("pin", "from and to");
                }
            } else {
                if self.from.as_deref().is_some() {
                    return refuse("from", "box or pin");
                }
                if self.to.as_deref().is_some() {
                    return refuse("to", "box or pin");
                }
                if !self.from_glue.is_empty() {
                    return refuse("from_glue", "box or pin");
                }
                if !self.to_glue.is_empty() {
                    return refuse("to_glue", "box or pin");
                }
                if !has_box && !has_pin {
                    return refuse("box", "box or pin");
                }
                (loc_x, loc_y) = add_master_loc(&r, master_id)?;
            }
        }
        let pg = add_load_page(ws, &r, a.container, a.page_dup)?;
        if a.kind == vsdx_vsd::KIND_SHAPE
            && let Some(node) = pg.shape(ws, &a)
        {
            node_refusal(&r, node, &at, "at", false)?;
        }
        scaled_refusal(&r, Some(&d), a.container, a.page_dup, &page_addr, "at")?;
        if self.kind == "connector" {
            return self.add_connector(
                ws,
                aliases,
                &r,
                &d,
                &pg,
                &page_addr,
                &parent,
                a.container,
                a.page_dup,
                scale,
            );
        }
        if master_1d {
            return self.add_master_connector(
                ws,
                aliases,
                &r,
                &d,
                &pg,
                &page_addr,
                &parent,
                a.container,
                a.page_dup,
                scale,
                master_id,
                &master_entry,
            );
        }
        self.add_shape(
            ws,
            &r,
            &d,
            &pg,
            &page_addr,
            &parent,
            scale,
            master_id,
            &master_entry,
            loc_x,
            loc_y,
        )
    }
}

/// addAddr resolves one address field through aliases: a $name becomes
/// the address an earlier op named, with any suffix that may follow
/// it, anything else is kept.
pub(crate) fn add_addr(raw: &str, aliases: &Aliases, field: &str) -> Result<String> {
    resolve_alias(raw, aliases, field)
}

/// addMaster resolves one master reference to its stored ID: a master
/// address (master2) or the name read shows it under (name or name_u), which
/// is ambiguous when several masters have it.
pub(crate) fn add_master(
    d: &vsdx_doc::Document,
    raw: &str,
) -> Result<(u32, vsdx_doc::MasterEntry)> {
    let with_part = |entry: vsdx_doc::MasterEntry| {
        if entry.part.is_empty() {
            return Err(not_editable(
                "master",
                &vsdx_vsd::master_id(entry.id),
                "it has no part",
            ));
        }
        Ok((entry.id, entry))
    };
    if let Ok(a) = vsdx_vsd::parse(raw)
        && a.kind == vsdx_vsd::KIND_MASTER
        && !a.in_master
    {
        return match d.master(a.container) {
            Some(entry) => with_part(entry),
            None => {
                Err(cli::err!(cli::CODE_NOT_FOUND, "master", "no master {raw}: not found").into())
            }
        };
    }
    let named = masters_named(d, raw);
    match &named[..] {
        [entry] => with_part(entry.clone()),
        [] => Err(cli::err!(
            cli::CODE_NOT_FOUND,
            "master",
            "no master {}: not found",
            gostd::fmt::q(raw)
        )
        .into()),
        _ => Err(ambiguous_master(raw, &named).into()),
    }
}

/// The masters read shows under name, as name or name_u, in stored order.
pub(crate) fn masters_named(d: &vsdx_doc::Document, name: &str) -> Vec<vsdx_doc::MasterEntry> {
    let masters = d.masters.borrow();
    let named = masters
        .iter()
        .filter(|e| name == e.name || (!e.name_u.is_empty() && name == e.name_u));
    named.cloned().collect()
}

/// The error of a master name that several masters have, with their
/// addresses.
fn ambiguous_master(name: &str, named: &[vsdx_doc::MasterEntry]) -> cli::Error {
    /// How many addresses the hint lists.
    const LISTED: usize = 20;
    let mut list: Vec<String> = named
        .iter()
        .take(LISTED)
        .map(|e| vsdx_vsd::master_id(e.id))
        .collect();
    if named.len() > LISTED {
        list.push(format!("{} more", named.len() - LISTED));
    }
    let mut e = cli::err!(
        cli::CODE_AMBIGUOUS,
        "master",
        "{} masters are named {}",
        named.len(),
        gostd::fmt::q(name)
    )
    .with_hint(format!("give the address of one: {}", list.join(", ")));
    e.matches = named.len() as i64;
    e
}

/// master_top is the resolver's top shape of a master and its sheet, or
/// the refusal of a master that has no readable one.
fn master_top(
    r: &vsdx_inherit::Resolver,
    master_id: u32,
) -> Result<(Rc<vsdx_inherit::Shape>, Rc<vsdx_sheet::Sheet>)> {
    let top = r.master_shape(Some(&instance_of(master_id)));
    let sheet = top.as_ref().and_then(|t| t.sheet.borrow().clone());
    match (top, sheet) {
        (Some(top), Some(sheet)) => Ok((top, sheet)),
        _ => Err(not_editable(
            "master",
            &vsdx_vsd::master_id(master_id),
            "it has no readable top shape",
        )),
    }
}

/// instance_of is a shape that stores nothing but its master.
pub(crate) fn instance_of(master_id: u32) -> vsdx_inherit::Shape {
    let h = vsdx_inherit::Shape::default();
    h.master.set(master_id);
    h.has_master.set(true);
    h
}

/// addMasterIs1D reports whether the master's top shape is 1-D: it
/// stores a BeginX cell, so its placement is its ends, not a box.
pub(crate) fn add_master_is1_d(r: &vsdx_inherit::Resolver, master_id: u32) -> Result<bool> {
    let (_, sheet) = master_top(r, master_id)?;
    Ok(sheet
        .cell(&vsdx_sheet::shape_cell(vsdx_vsd::CELL_BEGIN_X))
        .is_some())
}

/// addMasterTopShape returns the top shape element of the master's
/// contents: the first Shape of its Shapes, as the 2-D instance
/// writer and the 1-D instance writer both start from. It allocates
/// in proportion to the master, never to the page.
pub(crate) fn add_master_top_shape(d: &vsdx_doc::Document, master_id: u32) -> Result<Node> {
    let contents = d
        .master_contents(master_id)
        .map_err(|e| not_editable("master", &vsdx_vsd::master_id(master_id), vsdx_doc::why(&e)))?;
    contents
        .root()
        .and_then(add_shapes_child)
        .and_then(|top| shape_elements(top).next())
        .ok_or_else(|| {
            cli::err!(
                cli::CODE_OPERATION_FAILED,
                "master",
                "{} has no shapes",
                vsdx_vsd::master_id(master_id)
            )
            .into()
        })
}

/// shape_elements are the element children of a Shapes element whose
/// local name is Shape, in document order.
fn shape_elements(shapes: Node) -> impl Iterator<Item = Node> {
    shapes
        .elements_seq()
        .filter(|n| n.local() == vsdx_vsd::ELEM_SHAPE)
}

/// addMasterLoc returns the LocPin fractions of the master's top shape
/// and refuses a 1-D top, whose transform is its ends, not a box.
pub(crate) fn add_master_loc(r: &vsdx_inherit::Resolver, master_id: u32) -> Result<(f64, f64)> {
    let (top, sheet) = master_top(r, master_id)?;
    if sheet
        .cell(&vsdx_sheet::shape_cell(vsdx_vsd::CELL_BEGIN_X))
        .is_some()
    {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "master",
            "{} is a 1-D shape; use kind connector for a straight connector",
            vsdx_vsd::master_id(master_id)
        )
        .into());
    }
    let (mut width, mut height, mut loc_x, mut loc_y) = (0.0, 0.0, 0.0, 0.0);
    add_number_cell(r, Some(&top), vsdx_vsd::CELL_WIDTH, &mut width)?;
    add_number_cell(r, Some(&top), vsdx_vsd::CELL_HEIGHT, &mut height)?;
    add_number_cell(r, Some(&top), vsdx_vsd::CELL_LOC_PIN_X, &mut loc_x)?;
    add_number_cell(r, Some(&top), vsdx_vsd::CELL_LOC_PIN_Y, &mut loc_y)?;
    if !(width > 0.0 && height > 0.0) {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "master",
            "{} has no positive size",
            vsdx_vsd::master_id(master_id)
        )
        .into());
    }
    Ok((loc_x / width, loc_y / height))
}

/// addNumberCell reads the effective number of one shape-level cell into dst.
pub(crate) fn add_number_cell(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    name: &str,
    dst: &mut f64,
) -> Result<()> {
    let Some((cell, _)) = r.cell(h, &vsdx_sheet::shape_cell(name.to_string())) else {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, "master", "{name} is not stored").into());
    };
    let Some(v) = vsdx_vsd::number(&cell.v) else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "master",
            "{name} is not a number"
        )
        .into());
    };
    *dst = v;
    Ok(())
}

/// addLoadPage reads one page's height in inches and its written PageContents.
pub(crate) fn add_load_page(
    ws: &vsdx_edit::Workspace,
    r: &vsdx_inherit::Resolver,
    container: u32,
    dup: i64,
) -> Result<AddPage> {
    let pages_part = ws.pages_part();
    if !ws.package().has(pages_part) {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "the drawing has no pages part"
        )
        .into());
    }
    let page = vsdx_vsd::page_id(container, dup);
    let unreadable = |detail: String| not_editable("at", &page, detail);
    let pages_doc = ws
        .core()
        .tree(pages_part)
        .map_err(|e| unreadable(vsdx_doc::why(&e)))?;
    let mut page_node = None;
    let mut seen = 0;
    for c in pages_doc.root().into_iter().flat_map(|n| n.elements_seq()) {
        if c.local() != vsdx_vsd::ELEM_PAGE || !vsdx_vsd::is_main(c.space()) {
            continue;
        }
        if uint_attr(c, "ID") != Some(container) {
            continue;
        }
        seen += 1;
        if seen == dup {
            page_node = Some(c);
            break;
        }
    }
    let Some(page_node) = page_node else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no page {page}: not found").into());
    };
    let mut sheet_node = None;
    let mut rel_id = String::new();
    for c in page_node
        .elements_seq()
        .filter(|c| vsdx_vsd::is_main(c.space()))
    {
        if c.local() == vsdx_vsd::ELEM_PAGE_SHEET {
            sheet_node = Some(c);
        }
        if c.local() == vsdx_vsd::ELEM_REL {
            rel_id = c
                .attr_ns(vsdx_vsd::NS_REL, "id")
                .unwrap_or_default()
                .into_owned();
        }
    }
    if sheet_node.is_none() {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{page} has no page sheet; its size cannot be derived"
        )
        .into());
    }
    let height = add_page_height(r, sheet_node)?;
    if rel_id.is_empty() {
        return Err(unreadable("it has no part".to_string()));
    }
    let rels = ws
        .package()
        .rels(pages_part)
        .map_err(|e| unreadable(vsdx_doc::why(&e)))?;
    let Some(rel) = rels.get(&rel_id) else {
        return Err(unreadable("it has no part".to_string()));
    };
    let part_name = rels
        .target_part(&rel)
        .map_err(|e| unreadable(vsdx_doc::why(&e)))?;
    let contents = ws
        .core()
        .tree(&part_name)
        .map_err(|e| unreadable(vsdx_doc::why(&e)))?;
    match contents.root() {
        Some(root)
            if root.local() == vsdx_vsd::ELEM_PAGE_CONTENTS && vsdx_vsd::is_main(root.space()) =>
        {
            Ok(AddPage {
                height,
                part: part_name,
                root: Some(root),
            })
        }
        _ => Err(unreadable(format!(
            "it is not a {} part",
            vsdx_vsd::ELEM_PAGE_CONTENTS
        ))),
    }
}

/// uint_attr parses attribute name of n as a stored 32-bit ID.
fn uint_attr(n: Node, name: &str) -> Option<u32> {
    parse_id(&n.attr(name)?)
}

/// parse_id parses a stored 32-bit ID.
fn parse_id(v: &str) -> Option<u32> {
    strconv::parse_uint(v, 10, 32).ok().map(|u| u as u32)
}

/// set_style_id sets style i (line, fill, text) of h.
fn set_style_id(h: &vsdx_inherit::Shape, i: usize, id: u32) {
    let (mut styles, mut has) = (h.styles.get(), h.has_style.get());
    styles[i] = id;
    has[i] = true;
    h.styles.set(styles);
    h.has_style.set(has);
}

/// addPageHeight reads a page sheet's PageHeight through the resolver.
pub(crate) fn add_page_height(
    r: &vsdx_inherit::Resolver,
    sheet_node: impl Into<Option<Node>>,
) -> Result<f64> {
    let node = sheet_node.into();
    let shape = vsdx_inherit::Shape::default();
    shape.sheet.replace(Some(vsdx_sheet::index(node).0));
    for (name, value) in node.into_iter().flat_map(|n| n.attrs_seq()) {
        let i = match name {
            "LineStyle" => 0,
            "FillStyle" => 1,
            "TextStyle" => 2,
            _ => continue,
        };
        if let Some(id) = parse_id(&value) {
            set_style_id(&shape, i, id);
        }
    }
    r.cell(
        Some(&shape),
        &vsdx_sheet::shape_cell(vsdx_vsd::CELL_PAGE_HEIGHT),
    )
    .and_then(|(cell, _)| vsdx_vsd::number(&cell.v))
    .filter(|h| *h > 0.0)
    .ok_or_else(|| {
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "the page size cannot be derived"
        )
        .into()
    })
}

/// addParseGlue parses one glue reference into its target and point or
/// side.
pub(crate) fn add_parse_glue(
    raw: &str,
    aliases: &Aliases,
    page_addr: &str,
    container: u32,
    dup: i64,
    field: &str,
) -> Result<AddGlue> {
    let bad = || -> Error {
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "{raw} must be s12:3, s12:top, s12 or $name:3"
        )
        .into()
    };
    let (head, point_text, has_point) = strings::cut(raw, ":");
    let (mut point, mut side) = (0, "");
    if vsdx_place::is_side(point_text) {
        side = point_text;
    } else if has_point {
        point = strconv::atoi(point_text)
            .ok()
            .filter(|n| *n >= 0)
            .ok_or_else(bad)?;
    }
    if head.starts_with('$') || head.starts_with("page") {
        let target = resolve_alias(head, aliases, field)?;
        let a = match vsdx_vsd::parse(&target) {
            Ok(a) if a.kind == vsdx_vsd::KIND_SHAPE && !a.in_master => a,
            _ => {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    field,
                    "{target}: want a shape address"
                )
                .into());
            }
        };
        if a.container != container || a.page_dup != dup {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                field,
                "{target} is not on {page_addr}, the connector's page: glue stays on one page"
            )
            .into());
        }
        return Ok(AddGlue {
            target,
            id: a.shape,
            point,
            side: side.into(),
            has_point,
        });
    }
    let id = head.strip_prefix('s').and_then(parse_id).ok_or_else(bad)?;
    Ok(AddGlue {
        target: vsdx_vsd::shape_id(page_addr, id, 1),
        id,
        point,
        side: side.into(),
        has_point,
    })
}

/// addShapesChild returns the first Shapes element child of node.
pub(crate) fn add_shapes_child(node: Node) -> Option<Node> {
    node.elements_seq()
        .find(|c| c.local() == vsdx_vsd::ELEM_SHAPES && vsdx_vsd::is_main(c.space()))
}

/// addHead builds the resolver shape of one page shape element.
pub(crate) fn add_head(
    node: impl Into<Option<Node>>,
    master: u32,
    has: bool,
) -> Rc<vsdx_inherit::Shape> {
    let node = node.into();
    let h = vsdx_inherit::Shape::default();
    h.master.set(master);
    h.has_master.set(has);
    h.sheet.replace(Some(vsdx_sheet::index(node).0));
    for (name, value) in node.into_iter().flat_map(|n| n.attrs_seq()) {
        if !matches!(
            name,
            "Master" | "MasterShape" | "LineStyle" | "FillStyle" | "TextStyle"
        ) {
            continue;
        }
        let Some(id) = parse_id(&value) else {
            continue;
        };
        match name {
            "Master" => {
                h.master.set(id);
                h.has_master.set(true);
            }
            "MasterShape" => {
                h.master_shape.set(id);
                h.has_m_shape.set(true);
            }
            "LineStyle" => set_style_id(&h, 0, id),
            "FillStyle" => set_style_id(&h, 1, id),
            _ => set_style_id(&h, 2, id),
        }
    }
    Rc::new(h)
}

/// addTransform reads the effective transform of one shape.
pub(crate) fn add_transform(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
) -> Option<vsdx_place::Transform> {
    let num = |name: &str| {
        r.cell(h, &vsdx_sheet::shape_cell(name.to_string()))
            .and_then(|(c, _)| vsdx_vsd::number(&c.v))
    };
    let boolean = |name: &str| {
        r.cell(h, &vsdx_sheet::shape_cell(name.to_string()))
            .and_then(|(c, _)| vsdx_vsd::bool(&c.v))
    };
    Some(vsdx_place::Transform {
        pin_x: num(vsdx_vsd::CELL_PIN_X)?,
        pin_y: num(vsdx_vsd::CELL_PIN_Y)?,
        width: num(vsdx_vsd::CELL_WIDTH)?,
        height: num(vsdx_vsd::CELL_HEIGHT)?,
        loc_pin_x: num(vsdx_vsd::CELL_LOC_PIN_X)?,
        loc_pin_y: num(vsdx_vsd::CELL_LOC_PIN_Y)?,
        angle: num(vsdx_vsd::CELL_ANGLE)?,
        flip_x: boolean(vsdx_vsd::CELL_FLIP_X)?,
        flip_y: boolean(vsdx_vsd::CELL_FLIP_Y)?,
    })
}

/// transform_gap names the first transform cell of a shape that is not
/// stored, in it or in what it inherits from, or that holds no number or
/// boolean.
fn transform_gap(r: &vsdx_inherit::Resolver, h: &vsdx_inherit::Shape) -> String {
    for name in [
        vsdx_vsd::CELL_PIN_X,
        vsdx_vsd::CELL_PIN_Y,
        vsdx_vsd::CELL_WIDTH,
        vsdx_vsd::CELL_HEIGHT,
        vsdx_vsd::CELL_LOC_PIN_X,
        vsdx_vsd::CELL_LOC_PIN_Y,
        vsdx_vsd::CELL_ANGLE,
        vsdx_vsd::CELL_FLIP_X,
        vsdx_vsd::CELL_FLIP_Y,
    ] {
        let flip = name == vsdx_vsd::CELL_FLIP_X || name == vsdx_vsd::CELL_FLIP_Y;
        match r.cell(Some(h), &vsdx_sheet::shape_cell(name.to_string())) {
            None => return format!("its cell {name} is not stored"),
            Some((c, _)) if flip && vsdx_vsd::bool(&c.v).is_none() => {
                return format!("its cell {name} is not a boolean");
            }
            Some((c, _)) if !flip && vsdx_vsd::number(&c.v).is_none() => {
                return format!("its cell {name} is not a number");
            }
            Some(_) => {}
        }
    }
    String::new()
}

/// no_transform is the refusal, at field, of the shape at address, which
/// cannot be placed for the reason why.
pub(crate) fn no_transform(address: &str, field: &str, why: &str) -> gostd::Error {
    cli::err!(
        cli::CODE_OPERATION_FAILED,
        field,
        "{address} has no readable transform: {why}"
    )
    .into()
}

/// The reason of a shape whose group cannot be placed.
pub(crate) const GROUP_GAP: &str = "a group it is in has none";

/// addPoints reads the effective connection points of one shape.
pub(crate) fn add_points(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
) -> Vec<AddConnPt> {
    let mut out = Vec::new();
    for row in r.rows(h, vsdx_vsd::SECTION_CONNECTION) {
        if row.key.row_ix < 0 {
            continue;
        }
        let num = |cell: &str| {
            r.cell(h, &row.key.with_cell(cell.to_string()))
                .and_then(|(c, _)| vsdx_vsd::number(&c.v))
        };
        if let (Some(x), Some(y)) = (num("X"), num("Y")) {
            out.push(AddConnPt {
                ix: row.key.row_ix,
                x,
                y,
            });
        }
    }
    out
}

/// The most shapes add_locate looks up one by one. For more, one walk of
/// the page costs less, however deep the groups they are in.
const LOCATE_EACH: usize = 16;

/// addLocate returns the frame data of the wanted shapes of a page, those
/// it has. A few are found through the page's shape index and their groups,
/// so an operation on one shape does not cost a walk of the page.
pub(crate) fn add_locate(
    ws: &vsdx_edit::Workspace,
    pg: &AddPage,
    page_addr: &str,
    wanted: &BTreeMap<String, bool>,
    r: &vsdx_inherit::Resolver,
) -> Located {
    let Some(root) = pg.root.filter(|_| !wanted.is_empty()) else {
        return Located::new();
    };
    if wanted.len() > LOCATE_EACH {
        return locate_walk(root, page_addr, wanted, r);
    }
    let mut out = Located::new();
    for addr in wanted
        .iter()
        .filter(|(_, want)| **want)
        .map(|(addr, _)| addr)
    {
        // The walk names a shape by its place among those of its ID that
        // it reaches, so an ID the page repeats is left to it, and so is an
        // address written in another way than it writes them.
        let id = vsdx_vsd::parse(addr)
            .ok()
            .filter(|a| vsdx_vsd::shape_id(page_addr, a.shape, a.dup) == *addr);
        let Some(a) = id.filter(|a| ws.shape_in(&pg.part, root, a.shape, 2).is_none()) else {
            return locate_walk(root, page_addr, wanted, r);
        };
        if let Some(found) = pg.shape(ws, &a).and_then(|node| locate_up(root, node, r)) {
            out.insert(addr.clone(), found);
        }
    }
    debug_assert!(
        !ws.is_small_page(&pg.part, root) || out == locate_walk(root, page_addr, wanted, r),
        "{page_addr}: the index and the walk place {wanted:?} apart"
    );
    out
}

/// locate_up is the frame data of the shape node, from its groups up to
/// the page root; None for a shape the walk does not reach, which is one
/// that is not in the first Shapes of each element above it.
fn locate_up(root: Node, node: Node, r: &vsdx_inherit::Resolver) -> Option<AddLocated> {
    let mut groups = Vec::new();
    let mut at = node;
    loop {
        let shapes = at.parent()?;
        let above = shapes.parent()?;
        if add_shapes_child(above) != Some(shapes) {
            return None;
        }
        if above == root {
            break;
        }
        if !(above.local() == vsdx_vsd::ELEM_SHAPE && vsdx_vsd::is_main(above.space())) {
            return None;
        }
        groups.push(above);
        at = above;
    }
    let (mut f, mut m, mut has_m) = (vsdx_place::page(), 0, false);
    for &g in groups
        .iter()
        .rev()
        .filter(|g| uint_attr(**g, "ID").is_some())
    {
        let h = add_head(g, m, has_m);
        if let Some(t) = add_transform(r, Some(&h)) {
            f = f.child(&t);
        }
        if h.has_master.get() {
            (m, has_m) = (h.master.get(), true);
        }
    }
    let h = add_head(node, m, has_m);
    let t = add_transform(r, Some(&h));
    Some(located_at(node, &h, t, f, r))
}

/// located_at is the frame data of the shape node with resolver shape h,
/// transform t and parent frame f.
fn located_at(
    node: Node,
    h: &vsdx_inherit::Shape,
    t: Option<vsdx_place::Transform>,
    f: vsdx_place::Frame,
    r: &vsdx_inherit::Resolver,
) -> AddLocated {
    let typ = node.attr("Type").unwrap_or_default().into_owned();
    let ok = t.is_some();
    AddLocated {
        t: t.unwrap_or_default(),
        f,
        ok,
        gap: if ok {
            String::new()
        } else {
            transform_gap(r, h)
        },
        typ,
        pts: add_points(r, Some(h)),
        one_d: r
            .cell(Some(h), &vsdx_sheet::shape_cell(vsdx_vsd::CELL_BEGIN_X))
            .is_some(),
        node: Some(node),
    }
}

/// locate_walk is add_locate by one walk of the page.
fn locate_walk(
    root: Node,
    page_addr: &str,
    wanted: &BTreeMap<String, bool>,
    r: &vsdx_inherit::Resolver,
) -> Located {
    let mut out = Located::new();
    let Some(top) = add_shapes_child(root) else {
        return out;
    };
    struct Item {
        node: Node,
        f: vsdx_place::Frame,
        m: u32,
        has_m: bool,
    }
    fn push(stack: &mut Vec<Item>, shapes: Node, f: vsdx_place::Frame, m: u32, has_m: bool) {
        let mut n = shapes.last_child();
        while let Some(node) = n {
            if node.kind() == Kind::ElementNode
                && node.local() == vsdx_vsd::ELEM_SHAPE
                && vsdx_vsd::is_main(node.space())
                && !vsdx_vsd::deleted(node)
            {
                stack.push(Item { node, f, m, has_m });
            }
            n = node.prev_sibling();
        }
    }
    let mut stack = Vec::new();
    push(&mut stack, top, vsdx_place::page(), 0, false);
    let mut seen: HashMap<u32, i64> = HashMap::new();
    while let Some(it) = stack.pop() {
        let node = it.node;
        let nested = add_shapes_child(node);
        let Some(shape_id) = uint_attr(node, "ID") else {
            if let Some(nested) = nested {
                push(&mut stack, nested, it.f, it.m, it.has_m);
            }
            continue;
        };
        let count = seen.entry(shape_id).or_insert(0);
        *count += 1;
        let addr = vsdx_vsd::shape_id(page_addr, shape_id, *count);
        let want = wanted.get(&addr).copied().unwrap_or(false);
        if !want && nested.is_none() {
            continue;
        }
        let h = add_head(node, it.m, it.has_m);
        let t = add_transform(r, Some(&h));
        let child_f = match &t {
            Some(t) if nested.is_some() => it.f.child(t),
            _ => it.f,
        };
        if want {
            out.insert(addr, located_at(node, &h, t, it.f, r));
        }
        if let Some(nested) = nested {
            let (m, has) = if h.has_master.get() {
                (h.master.get(), true)
            } else {
                (it.m, it.has_m)
            };
            push(&mut stack, nested, child_f, m, has);
        }
    }
    out
}

/// addViewToParent maps a view point (points, y down) to parent inches.
pub(crate) fn add_view_to_parent(
    f: vsdx_place::Frame,
    view: geom::Pt,
    height: f64,
) -> Option<(f64, f64)> {
    let page_pt = vsdx_place::view(height).invert()?.apply(view);
    let parent_pt = f.m.invert()?.apply(page_pt);
    Some((parent_pt.x, parent_pt.y))
}

/// addParentFrame returns the frame of a parent group or the page frame.
pub(crate) fn add_parent_frame(parent: &str, located: &Located) -> Result<vsdx_place::Frame> {
    if parent.is_empty() {
        return Ok(vsdx_place::page());
    }
    let Some(loc) = located.get(parent) else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no shape {parent}: not found").into());
    };
    if loc.typ != vsdx_vsd::SHAPE_TYPE_GROUP {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, "at", "{parent} is not a group").into());
    }
    if !loc.ok {
        return Err(no_transform(parent, "at", &loc.gap));
    }
    Ok(loc.f.child(&loc.t))
}

/// next_id is the first of need new shape IDs on the page, or the refusal
/// of a page that has too few left.
fn next_id(ws: &vsdx_edit::Workspace, page_addr: &str, need: i64) -> Result<u32> {
    ws.next_shape_ids(page_addr, need)
        .or_else(|e| id_space_error(&e, page_addr).map(|()| 0))
}

impl ObjectAddSpec {
    /// addShape adds a master-less or master shape.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_shape(
        &self,
        ws: &vsdx_edit::Workspace,
        r: &vsdx_inherit::Resolver,
        d: &vsdx_doc::Document,
        pg: &AddPage,
        page_addr: &str,
        parent: &str,
        scale: f64,
        master_id: u32,
        master_entry: &vsdx_doc::MasterEntry,
        loc_x: f64,
        loc_y: f64,
    ) -> Result<Outcome> {
        let mut wanted = BTreeMap::new();
        if !parent.is_empty() {
            wanted.insert(parent.to_string(), true);
        }
        let frame = add_parent_frame(parent, &add_locate(ws, pg, page_addr, &wanted, r))?;
        let need = match self.master.is_empty() {
            true => 1,
            false => instance_shapes(d, master_id),
        };
        let new_id = next_id(ws, page_addr, need)?;
        let frag = if !self.master.is_empty() {
            add_master_shape(
                ws,
                d,
                r,
                new_id,
                master_id,
                master_entry,
                self,
                frame,
                pg.height,
                loc_x,
                loc_y,
                scale,
            )?
        } else {
            let (tr, subs) = if is_path_geom(&self.geom) {
                let (placed, subs) = path_box_spec(self);
                (
                    add_planned_transform(&placed, frame, pg.height, 0.5, 0.5, scale, "box")?,
                    subs,
                )
            } else {
                (
                    add_planned_transform(self, frame, pg.height, 0.5, 0.5, scale, "box")?,
                    Vec::new(),
                )
            };
            let mut shape = vsdx_emit::Shape {
                id: new_id,
                name: self.name.clone(),
                geom: self.geom.clone(),
                pin_x: tr.pin_x,
                pin_y: tr.pin_y,
                width: tr.width,
                height: tr.height,
                loc_pin_x: tr.loc_pin_x,
                loc_pin_y: tr.loc_pin_y,
                angle: tr.angle,
                flip_x: tr.flip_x,
                flip_y: tr.flip_y,
                style: 3,
                ..Default::default()
            };
            for sp in &subs {
                let points = rel_points(&sp.points, scale, &tr, frame, pg.height)?;
                shape.paths.push(vsdx_path::Subpath {
                    closed: sp.closed,
                    points,
                });
            }
            if let Some(fill) = &self.fill
                && !fill.none
                && fill.pattern.is_empty()
            {
                shape.fill_hex = fill.hex.clone();
            }
            if let Some(line) = &self.line
                && !line.none
            {
                shape.line_hex = line.color.clone();
                if let Some(w) = line.width {
                    shape.line_weight = w * scale / vsdx_vsd::POINTS_PER_INCH as f64;
                }
            }
            vsdx_emit::shape_xml(&shape)
                .map_err(|e| cli::err!(cli::CODE_OPERATION_FAILED, "box", "{e}"))?
        };
        let addr = ws.insert_shape(page_addr, parent, &frag)?;
        add_text(ws, &addr, self.html.as_ref())?;
        add_paint(ws, &addr, self, true, scale)?;
        Ok((addr.clone(), vec![addr], Vec::new(), String::new()))
    }
}

/// first_two are the coordinates of a point a plan gives.
fn first_two(p: &[f64]) -> Option<(f64, f64)> {
    Some((*p.first()?, *p.get(1)?))
}

/// scaled_box is the box a plan gives in points, or none when it does not
/// hold four numbers.
fn scaled_box(b: &[f64], scale: f64) -> Option<geom::GeomBox> {
    match b {
        [x, y, w, h, ..] => Some(geom::GeomBox {
            x: x * scale,
            y: y * scale,
            w: w * scale,
            h: h * scale,
            ..Default::default()
        }),
        _ => None,
    }
}

/// not_finite refuses a field that does not hold finite numbers.
fn not_finite(field: &str) -> Error {
    cli::err!(
        cli::CODE_OPERATION_FAILED,
        field,
        "{field} must hold finite numbers"
    )
    .into()
}

/// pin_unplaced refuses a pin that has no place in its frame.
fn pin_unplaced() -> Error {
    cli::err!(
        cli::CODE_OPERATION_FAILED,
        "pin",
        "the pin cannot be placed"
    )
    .into()
}

/// addPlannedTransform places one box or pin with Unplace or the pin map.
pub(crate) fn add_planned_transform(
    s: &ObjectAddSpec,
    frame: vsdx_place::Frame,
    height: f64,
    loc_x: f64,
    loc_y: f64,
    scale: f64,
    field: &str,
) -> Result<vsdx_place::Transform> {
    if let Some(b) = s.box_.as_deref() {
        let want = scaled_box(b, scale)
            .filter(|_| add_finite(b))
            .ok_or_else(|| not_finite("box"))?;
        return vsdx_place::unplace(frame, want, height, loc_x, loc_y).map_err(|e| {
            cli::err!(
                cli::CODE_OPERATION_FAILED,
                "box",
                "the box cannot be placed in {field}: {e}"
            )
            .into()
        });
    }
    let pin = s.pin.as_deref().unwrap_or_default();
    if !add_finite(pin) {
        return Err(not_finite("pin"));
    }
    if loc_x == 0.5 && loc_y == 0.5 && frame == vsdx_place::page() {
        return add_pin_transform(pin, scale, height);
    }
    add_pin_frame(pin, scale, height, frame, loc_x, loc_y)
}

/// addFinite reports whether every value is finite.
pub(crate) fn add_finite(v: &[f64]) -> bool {
    v.iter().all(|f| f.is_finite())
}

/// addPinTransform maps a centre pin of a master-less shape with a 1x1
/// inch size in the page frame.
pub(crate) fn add_pin_transform(
    pin: &[f64],
    scale: f64,
    height: f64,
) -> Result<vsdx_place::Transform> {
    let (x, y) = first_two(pin).ok_or_else(|| not_finite("pin"))?;
    let inv = vsdx_place::view(height).invert().ok_or_else(pin_unplaced)?;
    let p = inv.apply(geom::Pt {
        x: x * scale,
        y: y * scale,
    });
    Ok(vsdx_place::Transform {
        pin_x: p.x,
        pin_y: p.y,
        width: 1.0,
        height: 1.0,
        loc_pin_x: 0.5,
        loc_pin_y: 0.5,
        ..Default::default()
    })
}

/// addPinFrame maps a centre pin of a master instance in a group frame.
pub(crate) fn add_pin_frame(
    pin: &[f64],
    scale: f64,
    height: f64,
    frame: vsdx_place::Frame,
    loc_x: f64,
    loc_y: f64,
) -> Result<vsdx_place::Transform> {
    let (x, y) = first_two(pin).ok_or_else(|| not_finite("pin"))?;
    let (pin_x, pin_y) = add_view_to_parent(
        frame,
        geom::Pt {
            x: x * scale,
            y: y * scale,
        },
        height,
    )
    .ok_or_else(pin_unplaced)?;
    Ok(vsdx_place::Transform {
        pin_x,
        pin_y,
        loc_pin_x: loc_x,
        loc_pin_y: loc_y,
        ..Default::default()
    })
}

/// instance_name is the name of a new instance: the plan's, else the
/// master's universal name, else its name.
fn instance_name<'a>(s: &'a ObjectAddSpec, entry: &'a vsdx_doc::MasterEntry) -> &'a str {
    [&s.name, &entry.name_u]
        .into_iter()
        .find(|n| !n.is_empty())
        .unwrap_or(&entry.name)
}

/// addMasterShape builds the XML of one master instance.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_master_shape(
    _ws: &vsdx_edit::Workspace,
    d: &vsdx_doc::Document,
    _r: &vsdx_inherit::Resolver,
    new_id: u32,
    master_id: u32,
    entry: &vsdx_doc::MasterEntry,
    s: &ObjectAddSpec,
    frame: vsdx_place::Frame,
    height: f64,
    loc_x: f64,
    loc_y: f64,
    scale: f64,
) -> Result<Vec<u8>> {
    let name = instance_name(s, entry);
    let top_shape = add_master_top_shape(d, master_id)?;
    if let Some(b) = s.box_.as_deref() {
        let want = scaled_box(b, scale)
            .filter(|_| add_finite(b))
            .ok_or_else(|| not_finite("box"))?;
        let tr = vsdx_place::unplace(frame, want, height, loc_x, loc_y).map_err(|e| {
            cli::err!(
                cli::CODE_OPERATION_FAILED,
                "box",
                "the box cannot be placed: {e}"
            )
        })?;
        return Ok(add_instance_frag(
            top_shape, d, new_id, master_id, name, &tr, true,
        ));
    }
    let pin = s.pin.as_deref().unwrap_or_default();
    if pin.len() != 2 || !add_finite(pin) {
        return Err(not_finite("pin"));
    }
    let view = geom::Pt {
        x: pin[0] * scale,
        y: pin[1] * scale,
    };
    let (pin_x, pin_y) = add_view_to_parent(frame, view, height).ok_or_else(pin_unplaced)?;
    let tr = vsdx_place::Transform {
        pin_x,
        pin_y,
        ..Default::default()
    };
    Ok(add_instance_frag(
        top_shape, d, new_id, master_id, name, &tr, false,
    ))
}

/// instanceShapes returns how many shapes an instance of the master
/// holds, its nested ones included: the IDs addInstanceShape gives. It
/// is 1 for a master with no readable shape, which is refused later.
fn instance_shapes(d: &vsdx_doc::Document, master_id: u32) -> i64 {
    add_master_top_shape(d, master_id).map_or(1, count_instance_shapes)
}

/// countInstanceShapes counts the shapes addInstanceShape writes for
/// master_node. It recurses as deep as the tokenizer lets a tree nest.
fn count_instance_shapes(master_node: Node) -> i64 {
    let nested = add_shapes_child(master_node).into_iter();
    1 + nested
        .flat_map(shape_elements)
        .map(count_instance_shapes)
        .sum::<i64>()
}

/// addInstanceFrag writes one master instance and its nested instances.
pub(crate) fn add_instance_frag(
    top_shape: Node,
    _d: &vsdx_doc::Document,
    new_id: u32,
    master_id: u32,
    name: &str,
    tr: &vsdx_place::Transform,
    has_size: bool,
) -> Vec<u8> {
    let mut b = String::new();
    let mut next = new_id;
    add_instance_shape(
        &mut b, top_shape, &mut next, master_id, name, tr, has_size, true,
    );
    b.into_bytes()
}

/// write_names appends the NameU and Name attributes of name, if any.
fn write_names(b: &mut String, name: &str) {
    if !name.is_empty() {
        let escaped = ooxml_xmlscan::escape_attr(name, b'\'');
        b.push_str(&format!(" NameU='{escaped}' Name='{escaped}'"));
    }
}

/// stored_type is the Type attribute of a master shape, "Shape" when it
/// stores none, escaped for a single-quoted attribute.
fn stored_type(n: Node) -> String {
    match n.attr("Type") {
        Some(t) if !t.is_empty() => ooxml_xmlscan::escape_attr(&t, b'\'').into_owned(),
        _ => "Shape".to_string(),
    }
}

/// addInstanceShape writes one instance shape element for a master shape.
/// It recurses as deep as the tokenizer lets a tree nest.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_instance_shape(
    b: &mut String,
    master_node: Node,
    next: &mut u32,
    master_id: u32,
    name: &str,
    tr: &vsdx_place::Transform,
    has_size: bool,
    is_top: bool,
) {
    let id = *next;
    *next = next.wrapping_add(1);
    b.push_str(&format!("<{} ID='{id}'", vsdx_vsd::ELEM_SHAPE));
    if is_top {
        write_names(b, name);
    }
    b.push_str(&format!(" Type='{}'", stored_type(master_node)));
    if is_top {
        b.push_str(&format!(" Master='{master_id}'>"));
        let mut cell = |n: &str, v: f64| {
            b.push_str(&format!(
                "<Cell N='{n}' V='{}'/>",
                vsdx_vsd::format_inches(v)
            ))
        };
        cell(vsdx_vsd::CELL_PIN_X, tr.pin_x);
        cell(vsdx_vsd::CELL_PIN_Y, tr.pin_y);
        if has_size {
            cell(vsdx_vsd::CELL_WIDTH, tr.width);
            cell(vsdx_vsd::CELL_HEIGHT, tr.height);
        }
    } else {
        b.push_str(&format!(
            " MasterShape='{}'>",
            ooxml_xmlscan::escape_attr(&master_node.attr("ID").unwrap_or_default(), b'\'')
        ));
    }
    write_nested(b, master_node, next, master_id);
    b.push_str(&format!("</{}>", vsdx_vsd::ELEM_SHAPE));
}

/// write_nested writes the Shapes of an instance: one nested instance for
/// each shape under master_node.
fn write_nested(b: &mut String, master_node: Node, next: &mut u32, master_id: u32) {
    let Some(nested) = add_shapes_child(master_node) else {
        return;
    };
    b.push_str(&format!("<{}>", vsdx_vsd::ELEM_SHAPES));
    for n in shape_elements(nested) {
        add_instance_shape(
            b,
            n,
            next,
            master_id,
            "",
            &vsdx_place::Transform::default(),
            false,
            false,
        );
    }
    b.push_str(&format!("</{}>", vsdx_vsd::ELEM_SHAPES));
}

/// stale_ends is the stale detail of a new connector: its route, then each
/// end that is off its glue site.
fn stale_ends(addr: &str, route: bool, begin: bool, end: bool) -> String {
    let mut parts = Vec::new();
    if route {
        parts.push(format!("{addr} route"));
    }
    if begin {
        parts.push(format!("{addr} begin"));
    }
    if end {
        parts.push(format!("{addr} end"));
    }
    parts.join("; ")
}

/// coincide refuses a connector whose two ends are the same point.
fn coincide() -> Error {
    cli::err!(
        cli::CODE_OPERATION_FAILED,
        "to",
        "the connector ends coincide; give distinct from and to positions"
    )
    .into()
}

impl ObjectAddSpec {
    /// addMasterConnector adds an instance of a 1-D master (chunk
    /// CC3): its ends are from/to or from_glue/to_glue as for a
    /// master-less connector, its transform is the master's CC1
    /// evaluable cells re-evaluated over those ends and materialised
    /// as F="Inh", its Geometry is CC2's straight line, and it
    /// reports stale_values "<address> route" when the master is a
    /// dynamic connector, so apply sets RecalcDocument. A point
    /// with a glue places the end at the point and glues it, and
    /// reports stale_connector when the point is off the glue site,
    /// as object.set does since CC10.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_master_connector(
        &self,
        ws: &vsdx_edit::Workspace,
        aliases: &Aliases,
        r: &vsdx_inherit::Resolver,
        d: &vsdx_doc::Document,
        pg: &AddPage,
        page_addr: &str,
        parent: &str,
        container: u32,
        dup: i64,
        scale: f64,
        master_id: u32,
        entry: &vsdx_doc::MasterEntry,
    ) -> Result<Outcome> {
        let (from, to) = (self.from.as_deref(), self.to.as_deref());
        let (from_glued, to_glued) = (!self.from_glue.is_empty(), !self.to_glue.is_empty());
        let needs_ends = |field: &str| -> Error {
            cli::err!(
                cli::CODE_OPERATION_FAILED,
                field,
                "{} is a 1-D master: give from and to",
                vsdx_vsd::master_id(master_id)
            )
            .into()
        };
        if from.is_none() && !from_glued {
            return Err(needs_ends("from"));
        }
        if to.is_none() && !to_glued {
            return Err(needs_ends("to"));
        }
        let new_id = next_id(ws, page_addr, instance_shapes(d, master_id))?;
        let new_addr = vsdx_vsd::shape_id(page_addr, new_id, 1);
        let instance = instance_of(master_id);
        let master_h = Some(&instance);
        let mut wanted = BTreeMap::new();
        if !parent.is_empty() {
            wanted.insert(parent.to_string(), true);
        }
        let mut parse = |raw: &str, field: &str| -> Result<AddGlue> {
            if raw.is_empty() {
                return Ok(AddGlue::default());
            }
            let g = add_parse_glue(raw, aliases, page_addr, container, dup, field)?;
            if !g.has_point && !has_dynamic_master(r, master_h) {
                let target = BTreeMap::from([(g.target.clone(), true)]);
                let located = add_locate(ws, pg, page_addr, &target, r);
                let at = (&g, &located, pg.height);
                return Err(whole_glue_refusal(d, r, "the connector", field, raw, at));
            }
            wanted.insert(g.target.clone(), true);
            Ok(g)
        };
        let mut from_glue = parse(&self.from_glue, "from_glue")?;
        let mut to_glue = parse(&self.to_glue, "to_glue")?;
        let located = add_locate(ws, pg, page_addr, &wanted, r);
        let frame = add_parent_frame(parent, &located)?;
        from_glue.resolve_point(&located, "from_glue", pg.height)?;
        to_glue.resolve_point(&located, "to_glue", pg.height)?;
        let view_of = |point: Option<&[f64]>,
                       glued: bool,
                       g: &AddGlue,
                       field: &str,
                       glue_field: &str|
         -> Result<geom::Pt> {
            if let Some(point) = point
                && glued
                && !g.has_point
            {
                validate_glue_target(g, &located, glue_field)?;
                return match point {
                    [x, y] if add_finite(point) => Ok(geom::Pt {
                        x: x * scale,
                        y: y * scale,
                    }),
                    _ => Err(not_finite(field)),
                };
            }
            add_end_view(
                point, glued, g, &located, field, glue_field, pg.height, scale,
            )
        };
        let begin_whole = from_glued && !from_glue.has_point && from.is_none();
        let end_whole = to_glued && !to_glue.has_point && to.is_none();
        let (mut begin_view, mut end_view) = (geom::Pt::default(), geom::Pt::default());
        if !begin_whole {
            begin_view = view_of(from, from_glued, &from_glue, "from", "from_glue")?;
        }
        if !end_whole {
            end_view = view_of(to, to_glued, &to_glue, "to", "to_glue")?;
        }
        if begin_whole {
            let other = if end_whole {
                add_target_centre(&located, &to_glue, pg.height)
            } else {
                end_view
            };
            begin_view = whole_end_view(&from_glue, &located, other, "from_glue", pg.height)?;
        }
        if end_whole {
            end_view = whole_end_view(&to_glue, &located, begin_view, "to_glue", pg.height)?;
        }
        let off_site = |point: Option<&[f64]>,
                        glued: bool,
                        g: &AddGlue,
                        field: &str,
                        view: geom::Pt|
         -> bool {
            if point.is_none() || !glued {
                return false;
            }
            let req = EndRequest {
                glued: true,
                point_given: true,
                glue: g.clone(),
                ..Default::default()
            };
            let site = if g.has_point {
                add_site_view(g, &located, field, pg.height).ok()
            } else {
                None
            };
            end_off_site(&req, site, view, &located, pg.height)
        };
        let begin_stale = off_site(from, from_glued, &from_glue, "from_glue", begin_view);
        let end_stale = off_site(to, to_glued, &to_glue, "to_glue", end_view);
        let (begin_x, begin_y, end_x, end_y) = place_ends(frame, begin_view, end_view, pg.height)?;
        if begin_x == end_x && begin_y == end_y {
            return Err(coincide());
        }
        let field = if from_glued { "from_glue" } else { "from" };
        let tr = eval_transform(
            r, master_h, &new_addr, field, begin_x, begin_y, end_x, end_y,
        )?;
        let line = is_line_transform(r, master_h);
        let top_shape = add_master_top_shape(d, master_id)?;
        let frag = add_master_connector_frag(
            top_shape,
            new_id,
            master_id,
            instance_name(self, entry),
            line,
            tr,
            begin_y,
            end_y,
        );
        let addr = ws.insert_shape(page_addr, parent, &frag)?;
        let glue_end = |x: f64, y: f64, glued: bool, g: &AddGlue, begin: bool| {
            let mut e = vsdx_edit::GlueEnd {
                x,
                y,
                ..Default::default()
            };
            if glued {
                e.glue = true;
                e.target = g.id;
                if g.has_point {
                    e.point = g.point;
                    e.formula = glue_formula(g.id, g.point);
                } else {
                    e.whole = true;
                    e.formula = walk_formula(begin);
                }
            }
            e
        };
        let desired = tr.connector_ends(
            glue_end(begin_x, begin_y, from_glued, &from_glue, true),
            glue_end(end_x, end_y, to_glued, &to_glue, false),
        );
        ws.set_connector_ends(&addr, &desired)?;
        materialise_transform(ws, r, master_h, &addr, tr)?;
        if from_glued {
            write_trigger_glue(ws, r, master_h, &addr, CELL_BEG_TRIGGER, from_glue.id)?;
        }
        if to_glued {
            write_trigger_glue(ws, r, master_h, &addr, CELL_END_TRIGGER, to_glue.id)?;
        }
        if let Ok(a2) = vsdx_vsd::parse(&addr)
            && let Some(node) = pg.shape(ws, &a2)
            && let Ok(part) = connector_page_part(ws, d, &a2)
        {
            write_geometry1(ws, &part, &addr, node, line, tr, begin_y, end_y)?;
        }
        add_text(ws, &addr, self.html.as_ref())?;
        add_paint(ws, &addr, self, false, scale)?;
        let stale = stale_ends(
            &addr,
            is_dynamic_connector(r, master_h),
            begin_stale,
            end_stale,
        );
        Ok((addr.clone(), vec![addr], Vec::new(), stale))
    }
}

/// place_ends maps a connector's two view points to parent inches: the
/// begin's x and y, then the end's.
fn place_ends(
    frame: vsdx_place::Frame,
    begin: geom::Pt,
    end: geom::Pt,
    height: f64,
) -> Result<(f64, f64, f64, f64)> {
    let Some((begin_x, begin_y)) = add_view_to_parent(frame, begin, height) else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "from",
            "the begin cannot be placed"
        )
        .into());
    };
    let Some((end_x, end_y)) = add_view_to_parent(frame, end, height) else {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, "to", "the end cannot be placed").into());
    };
    Ok((begin_x, begin_y, end_x, end_y))
}

/// addTargetCentre returns the view point of the centre (the
/// LocPin site) of the glue target g, or the zero point when it
/// cannot be read: the direction cue for a whole-glue end whose
/// other end is itself whole glue.
pub(crate) fn add_target_centre(located: &Located, g: &AddGlue, height: f64) -> geom::Pt {
    match located.get(&g.target) {
        Some(loc) if loc.ok => {
            vsdx_place::site(loc.f, &loc.t, loc.t.loc_pin_x, loc.t.loc_pin_y, height)
        }
        _ => geom::Pt::default(),
    }
}

/// addMasterConnectorFrag writes the fragment of one 1-D master
/// instance: the top shape with Master (and MasterShape on its
/// nested instances, as addInstanceShape writes them), named name,
/// and a Geometry section with CC2's straight line: MoveTo (0,
/// yb) and LineTo (Width, ye), at Height/2 in the line family and
/// at LocPinY+(BeginY-PinY) and LocPinY+(EndY-PinY) in the dynamic
/// family. The ends, triggers and transform cells are written
/// after the insert by SetConnectorEnds, writeTriggerGlue and
/// materialiseTransform, so this allocates in proportion to the
/// fragment and the master's nested shapes only.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_master_connector_frag(
    top_shape: Node,
    new_id: u32,
    master_id: u32,
    name: &str,
    line: bool,
    tr: EndOfConnector,
    begin_y: f64,
    end_y: f64,
) -> Vec<u8> {
    use vsdx_vsd::{
        ELEM_CELL, ELEM_ROW, ELEM_SECTION, ELEM_SHAPE, SECTION_GEOMETRY, format_inches,
    };
    let mut b = format!("<{ELEM_SHAPE} ID='{new_id}'");
    let mut next = new_id.wrapping_add(1);
    write_names(&mut b, name);
    b.push_str(&format!(
        " Type='{}' Master='{master_id}'>",
        stored_type(top_shape)
    ));
    let (yb, ye) = geometry1_y(line, tr, begin_y, end_y);
    b.push_str(&format!("<{ELEM_SECTION} N='{SECTION_GEOMETRY}' IX='0'>"));
    b.push_str(&format!("<{ELEM_ROW} T='MoveTo' IX='1'>"));
    b.push_str(&format!("<{ELEM_CELL} N='X' V='0'/>"));
    b.push_str(&format!("<{ELEM_CELL} N='Y' V='{}'/>", format_inches(yb)));
    b.push_str(&format!("</{ELEM_ROW}>"));
    b.push_str(&format!("<{ELEM_ROW} T='LineTo' IX='2'>"));
    b.push_str(&format!(
        "<{ELEM_CELL} N='X' V='{}'/>",
        format_inches(tr.width)
    ));
    b.push_str(&format!("<{ELEM_CELL} N='Y' V='{}'/>", format_inches(ye)));
    b.push_str(&format!("</{ELEM_ROW}></{ELEM_SECTION}>"));
    write_nested(&mut b, top_shape, &mut next, master_id);
    b.push_str(&format!("</{ELEM_SHAPE}>"));
    b.into_bytes()
}

impl ObjectAddSpec {
    /// addConnector adds a master-less straight connector.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_connector(
        &self,
        ws: &vsdx_edit::Workspace,
        aliases: &Aliases,
        r: &vsdx_inherit::Resolver,
        d: &vsdx_doc::Document,
        pg: &AddPage,
        page_addr: &str,
        parent: &str,
        container: u32,
        dup: i64,
        scale: f64,
    ) -> Result<Outcome> {
        let (from, to) = (self.from.as_deref(), self.to.as_deref());
        let (from_glued, to_glued) = (!self.from_glue.is_empty(), !self.to_glue.is_empty());
        let mut wanted = BTreeMap::new();
        if !parent.is_empty() {
            wanted.insert(parent.to_string(), true);
        }
        let mut parse = |raw: &str, field: &str| -> Result<AddGlue> {
            if raw.is_empty() {
                return Ok(AddGlue::default());
            }
            let g = add_parse_glue(raw, aliases, page_addr, container, dup, field)?;
            if !g.has_point {
                let target = BTreeMap::from([(g.target.clone(), true)]);
                let located = add_locate(ws, pg, page_addr, &target, r);
                let at = (&g, &located, pg.height);
                return Err(whole_glue_refusal(d, r, "the connector", field, raw, at));
            }
            wanted.insert(g.target.clone(), true);
            Ok(g)
        };
        let mut from_glue = parse(&self.from_glue, "from_glue")?;
        let mut to_glue = parse(&self.to_glue, "to_glue")?;
        let located = add_locate(ws, pg, page_addr, &wanted, r);
        let frame = add_parent_frame(parent, &located)?;
        from_glue.resolve_point(&located, "from_glue", pg.height)?;
        to_glue.resolve_point(&located, "to_glue", pg.height)?;
        let begin_view = add_end_view(
            from,
            from_glued,
            &from_glue,
            &located,
            "from",
            "from_glue",
            pg.height,
            scale,
        )?;
        let end_view = add_end_view(
            to, to_glued, &to_glue, &located, "to", "to_glue", pg.height, scale,
        )?;
        let off_site = |point: Option<&[f64]>,
                        glued: bool,
                        g: &AddGlue,
                        field: &str,
                        view: geom::Pt|
         -> bool {
            point.is_some()
                && glued
                && add_site_view(g, &located, field, pg.height).is_ok_and(|site| {
                    math::hypot(view.x - site.x, view.y - site.y) > vsdx_place::GLUE_TOLERANCE
                })
        };
        let begin_stale = off_site(from, from_glued, &from_glue, "from_glue", begin_view);
        let end_stale = off_site(to, to_glued, &to_glue, "to_glue", end_view);
        let (begin_x, begin_y, end_x, end_y) = place_ends(frame, begin_view, end_view, pg.height)?;
        let new_id = next_id(ws, page_addr, 1)?;
        let begin = vsdx_emit::End {
            x: begin_x,
            y: begin_y,
            glued: from_glued,
            target: from_glue.id,
            point: from_glue.point,
        };
        let end = vsdx_emit::End {
            x: end_x,
            y: end_y,
            glued: to_glued,
            target: to_glue.id,
            point: to_glue.point,
        };
        let (mut frag, connects) =
            vsdx_emit::connector_xml(new_id, begin, end).ok_or_else(coincide)?;
        if !self.name.is_empty() {
            frag = add_named_connector(&frag, &self.name);
        }
        let addr = ws.insert_shape(page_addr, parent, &frag)?;
        if !connects.is_empty() {
            ws.insert_connects(page_addr, &connects)?;
        }
        add_text(ws, &addr, self.html.as_ref())?;
        add_paint(ws, &addr, self, false, scale)?;
        let stale = stale_ends(&addr, false, begin_stale, end_stale);
        Ok((addr.clone(), vec![addr], Vec::new(), stale))
    }
}

/// addEndView returns one connector end as a view point in points.
/// A point with a glue is the point (the glue is validated); a
/// glue without a point is the site.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_end_view(
    point: Option<&[f64]>,
    glued: bool,
    g: &AddGlue,
    located: &Located,
    field: &str,
    glue_field: &str,
    height: f64,
    scale: f64,
) -> Result<geom::Pt> {
    if let Some(point) = point {
        let [x, y] = point else {
            return Err(not_finite(field));
        };
        if !add_finite(point) {
            return Err(not_finite(field));
        }
        if glued {
            add_site_view(g, located, glue_field, height)?;
        }
        return Ok(geom::Pt {
            x: x * scale,
            y: y * scale,
        });
    }
    if !glued {
        return Err(not_finite(field));
    }
    add_site_view(g, located, glue_field, height)
}

/// addSiteView returns the view point of glue g's connection point
/// in located, refusing a missing target or point at glueField.
pub(crate) fn add_site_view(
    g: &AddGlue,
    located: &Located,
    glue_field: &str,
    height: f64,
) -> Result<geom::Pt> {
    let loc = glue_target(g, located, glue_field)?;
    match loc.pts.iter().find(|pt| pt.ix.wrapping_add(1) == g.point) {
        Some(pt) => Ok(vsdx_place::site(loc.f, &loc.t, pt.x, pt.y, height)),
        None => Err(cli::err!(
            cli::CODE_NOT_FOUND,
            glue_field,
            "connection point {} of {} is not found: {}",
            g.point,
            g.target,
            point_list(loc, height)
        )
        .with_hint(no_points_hint(loc, &g.target, glue_field))
        .into()),
    }
}

/// addNamedConnector writes Name attributes into one connector fragment.
pub(crate) fn add_named_connector(frag: &[u8], name: &str) -> Vec<u8> {
    let mut insert = String::new();
    write_names(&mut insert, name);
    let needle = b" Type='Shape'";
    let at = frag
        .windows(needle.len())
        .position(|w| w == needle)
        .unwrap_or(0);
    [&frag[..at], insert.as_bytes(), &frag[at..]].concat()
}

/// addText writes the HTML of one new shape through emit (in the
/// canonical row form, emit.CanonicalTextXML) and SetText.
pub(crate) fn add_text(ws: &vsdx_edit::Workspace, addr: &str, html: Option<&String>) -> Result<()> {
    let Some(html) = html else {
        return Ok(());
    };
    let refused = |e: Error| cli::err!(cli::CODE_OPERATION_FAILED, "html", "{e}");
    let (body, formats) = vsdx_text::parse_html(html).map_err(refused)?;
    if let Some(run) = body
        .paras
        .iter()
        .flat_map(|p| &p.runs)
        .find(|run| !run.ref_.is_empty())
    {
        return Err(cli::err!(
            cli::CODE_NOT_FOUND,
            "html",
            "field {} is not in {addr}",
            run.ref_
        )
        .into());
    }
    let at_shape = |e: Error| gostd::errorf!(wrap e; "vsdx object.add text {addr}: {e}");
    let a = vsdx_vsd::parse(addr).map_err(at_shape)?;
    let st = load_style_shape(ws, &a, addr)?;
    let base = text_base(&st.res, st.shape.as_deref());
    let (sections, text_el) =
        vsdx_emit::canonical_text_xml(&body, &formats, Some(&base)).map_err(refused)?;
    ws.set_text(addr, &sections, &text_el).map_err(at_shape)
}

/// addPaint writes fill and line overrides not already in the fragment
/// (a pattern fill is never in it). scale is how many points one of the
/// plan's units is.
pub(crate) fn add_paint(
    ws: &vsdx_edit::Workspace,
    addr: &str,
    s: &ObjectAddSpec,
    emitted: bool,
    scale: f64,
) -> Result<()> {
    let cell = |n: &str, v: &str| EditCell {
        n: n.to_string(),
        v: v.to_string(),
        ..Default::default()
    };
    let mut cells = Vec::new();
    if let Some(fill) = &s.fill {
        if fill.none {
            cells.push(cell(vsdx_vsd::CELL_FILL_PATTERN, "0"));
        } else if !emitted || !fill.pattern.is_empty() {
            cells.extend(fill_cells(fill, &fill.hex));
        }
    }
    if let Some(line) = &s.line {
        if line.none {
            cells.push(cell(vsdx_vsd::CELL_LINE_PATTERN, "0"));
        } else {
            if !line.color.is_empty() && !emitted {
                cells.push(cell(vsdx_vsd::CELL_LINE_COLOR, &line.color));
            }
            if let Some(w) = line.width
                && !emitted
            {
                cells.push(cell(
                    vsdx_vsd::CELL_LINE_WEIGHT,
                    &vsdx_vsd::format_inches(w * scale / vsdx_vsd::POINTS_PER_INCH as f64),
                ));
            }
            if !line.dash.is_empty() {
                cells.push(cell(vsdx_vsd::CELL_LINE_PATTERN, &line.dash));
            }
        }
    }
    if cells.is_empty() {
        return Ok(());
    }
    ws.set_cells(addr, &cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_connector_before_its_type() {
        assert_eq!(
            add_named_connector(b"<Shape ID='1' Type='Shape'/>", "A"),
            b"<Shape ID='1' NameU='A' Name='A' Type='Shape'/>"
        );
        assert_eq!(
            add_named_connector(b"<x/>", "A"),
            b" NameU='A' Name='A'<x/>"
        );
    }

    #[test]
    fn parses_glue() {
        let parse = |raw: &str| add_parse_glue(raw, &Aliases::new(), "page0", 0, 1, "from_glue");
        assert_eq!(
            parse("s12:3").unwrap(),
            AddGlue {
                target: "page0/s12".into(),
                id: 12,
                point: 3,
                has_point: true,
                ..Default::default()
            }
        );
        assert_eq!(
            parse("s12").unwrap(),
            AddGlue {
                target: "page0/s12".into(),
                id: 12,
                point: 0,
                has_point: false,
                ..Default::default()
            }
        );
        for raw in [
            "s12:-1",
            "s12:",
            "s12:x",
            "12:1",
            "s",
            "s+1",
            "s4294967296",
            "",
        ] {
            assert_eq!(
                parse(raw).unwrap_err().to_string(),
                format!("operation_failed from_glue: {raw} must be s12:3, s12:top, s12 or $name:3")
            );
        }
    }
}
