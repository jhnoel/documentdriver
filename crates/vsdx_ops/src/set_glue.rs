use crate::*;
use gostd::{Error, Result, math};
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_edit::{EditCell, GlueEnd};

/// moved reports whether end is off the stored coordinates.
fn moved(end: &GlueEnd, stored: (f64, f64)) -> bool {
    end.x != stored.0 || end.y != stored.1
}

/// setEnds applies the from, to, from_glue and to_glue fields of an
/// object.set to a 1-D shape (chunk OSG; run_object_set.go calls it
/// for the fields given; chunk CC2 adds Visio-authored connectors).
/// A free end (from/to) is placed at the view point and freed: its
/// Connect row and end formula go, its V becomes the point, and
/// its trigger cell is freed as for "none". A point with a glue
/// writes the point and glues. A point glue
/// (from_glue/to_glue "s2:2") writes the create form
/// (PAR(PNT(Sheet.N!Connections.Xk, ...)) on the end's cells and a
/// Connect row) and moves the end to the site, with the trigger
/// _XFTRIGGER(Sheet.N!EventXFMod) V 2. Whole-shape glue ("s2")
/// writes the _WALKGLUE form and a ToCell PinX ToPart 3 Connect
/// row when the connector is from a master with Visio's dynamic
/// glue cells, the cached end at the midpoint of the target's box
/// edge facing the other end; otherwise operation_failed at the
/// glue field. "none" frees the end and keeps its V. The transform
/// cells are re-evaluated over the closed evaluator (decision c-R):
/// every cell whose formula is CC1-evaluable gets its new V with
/// F kept (Inh materialised with F="Inh"), and Geometry1 is
/// rewritten as the straight two-point line. A dynamic free-end
/// write reports stale-values "<address> route". Changed is the
/// shape's address, or nothing for an identity write. Stale names
/// a dependent the write did not rewrite ("" when there is none),
/// for apply's stale-values report.
pub(crate) fn set_ends(
    ws: &vsdx_edit::Workspace,
    s: &ObjectSetSpec,
    aliases: &BTreeMap<String, String>,
    units: &str,
) -> Result<(Vec<String>, String)> {
    use vsdx_vsd::{CELL_BEGIN_X, CELL_BEGIN_Y, CELL_END_X, CELL_END_Y};
    let nothing = || Ok((Vec::new(), String::new()));
    let (from, to) = (s.from.as_deref(), s.to.as_deref());
    if from.is_none() && to.is_none() && s.from_glue.is_none() && s.to_glue.is_none() {
        return nothing();
    }
    let shape_addr = resolve_shape(&s.at, aliases)?;
    let a =
        vsdx_vsd::parse(&shape_addr).map_err(|e| cli::err!(cli::CODE_NOT_FOUND, "at", "{e}"))?;
    let d = vsdx_doc::open(&ws.package())?;
    if d.kind.get() == vsdx_doc::STENCIL {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{shape_addr} is in a stencil: stencils cannot be edited"
        )
        .into());
    }
    // A from with a from_glue (and a to with a to_glue) is accepted,
    // as pptx does: the end is written at the point and glued.
    let not_finite = |field: &str| -> Error {
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "{field} must hold finite numbers"
        )
        .into()
    };
    for (field, point) in [("from", from), ("to", to)] {
        if point.is_some_and(|p| !add_finite(p)) {
            return Err(not_finite(field));
        }
    }
    let page_addr = vsdx_vsd::page_id(a.container, a.page_dup);
    let mut begin_req = parse_end_request(
        from,
        s.from_glue.as_ref(),
        aliases,
        &page_addr,
        a.container,
        a.page_dup,
        "from_glue",
    )?;
    let mut end_req = parse_end_request(
        to,
        s.to_glue.as_ref(),
        aliases,
        &page_addr,
        a.container,
        a.page_dup,
        "to_glue",
    )?;
    let r = vsdx_inherit::new(&d);
    let pg = add_load_page(ws, &r, a.container, a.page_dup)?;
    let mut wanted = BTreeMap::from([(shape_addr.clone(), true)]);
    for req in [&begin_req, &end_req] {
        if req.glued {
            wanted.insert(req.glue.target.clone(), true);
        }
    }
    let missing = || -> Error {
        cli::err!(
            cli::CODE_NOT_FOUND,
            "at",
            "no shape {shape_addr}: not found"
        )
        .into()
    };
    let root = pg.root.ok_or_else(missing)?;
    let located = add_locate(ws, &pg, &page_addr, &wanted, &r);
    let loc = located.get(&shape_addr).ok_or_else(missing)?;
    if !loc.ok {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{shape_addr} has no readable transform"
        )
        .into());
    }
    let node = pg.shape(ws, &a).ok_or_else(missing)?;
    node_refusal(&r, node, &shape_addr, "at", false)?;
    let cur = EndsCurrent {
        r: r.clone(),
        h: add_head(node, 0, false),
        node: Some(node),
    };
    let h = Some(&*cur.h);
    if r.cell(h, &vsdx_sheet::shape_cell(CELL_BEGIN_X)).is_none() {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{shape_addr} is not a 1-D shape: from/to and glue apply to a connector"
        )
        .into());
    }
    let stored = |name: &str| match cur.number(name) {
        Some(v) => Ok(v),
        None => ends_cell_refusal(&shape_addr, name).map(|()| 0.0),
    };
    let begin_at = (stored(CELL_BEGIN_X)?, stored(CELL_BEGIN_Y)?);
    let end_at = (stored(CELL_END_X)?, stored(CELL_END_Y)?);
    begin_req
        .glue
        .resolve_point(&located, "from_glue", pg.height)?;
    end_req.glue.resolve_point(&located, "to_glue", pg.height)?;
    let scale = if units == "in" {
        vsdx_vsd::POINTS_PER_INCH as f64
    } else {
        1.0
    };
    let mut begin_view = vsdx_place::point(loc.f, begin_at.0, begin_at.1, pg.height);
    let mut end_view = vsdx_place::point(loc.f, end_at.0, end_at.1, pg.height);
    // An end the plan gives as read shows it writes nothing (CC4,
    // docs/contract.md: read's output sent back is a no-op): a
    // point equal to the shown end, in read's rounding, with no
    // glue given keeps the end's glue; a glue equal to the end's
    // current glue, alone or with the shown point, is unchanged
    // when the end already stores Visio's glue formulas. A
    // Connector with the Connect row but no formula (V5 stores
    // none) is a real write for its glue, not an identity.
    if end_unchanged(
        &begin_req,
        from,
        s.from_glue.as_ref(),
        begin_view,
        scale,
        || glue_unchanged(root, a.shape, true, &begin_req, &cur),
    ) {
        begin_req = EndRequest::default();
    }
    if end_unchanged(&end_req, to, s.to_glue.as_ref(), end_view, scale, || {
        glue_unchanged(root, a.shape, false, &end_req, &cur)
    }) {
        end_req = EndRequest::default();
    }
    if !begin_req.present && !end_req.present {
        return nothing();
    }
    if begin_req.point_given || end_req.point_given {
        let field = if begin_req.point_given { "from" } else { "to" };
        scaled_refusal(&r, Some(&d), a.container, a.page_dup, &page_addr, field)?;
    }
    // The view point of an end that is given or point glued, and the
    // site of a point glue given with a point.
    let given_view = |req: &EndRequest,
                      point: Option<&[f64]>,
                      now: geom::Pt,
                      field: &str,
                      glue_field: &str|
     -> Result<(geom::Pt, Option<geom::Pt>)> {
        let site = if req.glued && req.glue.has_point {
            Some(add_end_view(
                None, true, &req.glue, &located, field, glue_field, pg.height, scale,
            )?)
        } else {
            None
        };
        if !req.point_given {
            return Ok((site.unwrap_or(now), None));
        }
        let Some(&[x, y]) = point else {
            return Err(not_finite(field));
        };
        Ok((
            geom::Pt {
                x: x * scale,
                y: y * scale,
            },
            site,
        ))
    };
    let (begin_site, end_site);
    (begin_view, begin_site) = given_view(&begin_req, from, begin_view, "from", "from_glue")?;
    (end_view, end_site) = given_view(&end_req, to, end_view, "to", "to_glue")?;
    let whole_view =
        |req: &EndRequest, view: geom::Pt, other: geom::Pt, field: &str| -> Result<geom::Pt> {
            if !req.is_whole() {
                return Ok(view);
            }
            if !has_dynamic_master(&r, h) {
                let raw = match field {
                    "from_glue" => &s.from_glue,
                    _ => &s.to_glue,
                };
                let raw = raw.as_deref().unwrap_or_default();
                let at = (&req.glue, &located, pg.height);
                return Err(whole_glue_refusal(&d, &r, &shape_addr, field, raw, at));
            }
            if req.point_given {
                validate_glue_target(&req.glue, &located, field)?;
                return Ok(view);
            }
            whole_end_view(&req.glue, &located, other, field, pg.height)
        };
    begin_view = whole_view(&begin_req, begin_view, end_view, "from_glue")?;
    end_view = whole_view(&end_req, end_view, begin_view, "to_glue")?;
    let check_field = ends_check_field(&begin_req, &end_req);
    check_connector_editable(&r, h, &shape_addr, check_field)?;
    let begin_end = desired_end(
        &begin_req,
        &cur,
        loc,
        begin_view,
        pg.height,
        CELL_BEGIN_X,
        CELL_BEGIN_Y,
        "from",
        true,
    )?;
    let end_end = desired_end(
        &end_req, &cur, loc, end_view, pg.height, CELL_END_X, CELL_END_Y, "to", false,
    )?;
    let mut tr = eval_transform(
        &r,
        h,
        &shape_addr,
        check_field,
        begin_end.x,
        begin_end.y,
        end_end.x,
        end_end.y,
    )?;
    let ends_moved = moved(&begin_end, begin_at) || moved(&end_end, end_at);
    if !ends_moved {
        // Ends unchanged (for example "none" with its V
        // kept): the cached transform and Geometry1 stay
        // byte for byte, so re-evaluation drift must not
        // write. The current transform is the stored one.
        let t = &loc.t;
        tr = EndOfConnector {
            pin_x: t.pin_x,
            pin_y: t.pin_y,
            width: t.width,
            height: t.height,
            loc_pin_x: t.loc_pin_x,
            loc_pin_y: t.loc_pin_y,
            angle: t.angle,
            present: true,
        };
    }
    if !tr.width.is_finite() {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "to",
            "the connector ends cannot form a 1-D transform"
        )
        .into());
    }
    let (begin_y, end_y) = (begin_end.y, end_end.y);
    check_end_formulas(
        &shape_addr,
        ends_field_for(&begin_req, true),
        &begin_end,
        &cur,
        CELL_BEGIN_X,
        CELL_BEGIN_Y,
    )?;
    check_end_formulas(
        &shape_addr,
        ends_field_for(&end_req, false),
        &end_end,
        &cur,
        CELL_END_X,
        CELL_END_Y,
    )?;
    let mut changed = ws
        .set_connector_ends(&shape_addr, &tr.connector_ends(begin_end, end_end))
        .map_err(|e| {
            if e.is(&vsdx_edit::err_not_found()) {
                cli::err!(cli::CODE_NOT_FOUND, "at", "{e}").into()
            } else if e.find::<vsdx_edit::Unreadable>().is_some() {
                e
            } else {
                cli::err!(cli::CODE_INTERNAL, "", "{e}").into()
            }
        })?;
    let part = connector_page_part(ws, &d, &a)?;
    changed |= materialise_transform(ws, &r, h, &shape_addr, tr)?;
    for (req, trigger) in [(&begin_req, CELL_BEG_TRIGGER), (&end_req, CELL_END_TRIGGER)] {
        if !req.present {
            continue;
        }
        changed |= if req.glued {
            write_trigger_glue(ws, &r, h, &shape_addr, trigger, req.glue.id)?
        } else {
            free_trigger(ws, &part, &r, h, &shape_addr, trigger, node)?
        };
    }
    if ends_moved {
        changed |= write_geometry1(
            ws,
            &part,
            &shape_addr,
            node,
            is_line_transform(&r, h),
            tr,
            begin_y,
            end_y,
        )?;
    }
    if !changed {
        return nothing();
    }
    let mut stale_parts = Vec::new();
    if ends_moved {
        if is_dynamic_connector(&r, h) {
            stale_parts.push(format!("{shape_addr} route"));
        } else {
            stale_parts.push(ends_stale(node, &shape_addr));
        }
    }
    for (req, site, view, end) in [
        (&begin_req, begin_site, begin_view, "begin"),
        (&end_req, end_site, end_view, "end"),
    ] {
        if req.point_given && req.glued && end_off_site(req, site, view, &located, pg.height) {
            stale_parts.push(format!("{shape_addr} {end} left stale (stale-connector)"));
        }
    }
    stale_parts.retain(|p| !p.is_empty());
    Ok((vec![shape_addr], stale_parts.join("; ")))
}

/// endUnchanged reports whether one end's request asks for nothing
/// read does not already show: a point with no glue field equal to
/// cur (the end as read shows it, in read's rounding: see
/// shownPoint), whatever glue the end has, which it keeps; or a
/// glue for which same reports true, given alone or with a point
/// equal to cur. "none" is never unchanged here: freeing an end is
/// setEnds' own write, an identity there when the end is free.
pub(crate) fn end_unchanged(
    req: &EndRequest,
    point: Option<&[f64]>,
    glue: Option<&String>,
    cur: geom::Pt,
    scale: f64,
    same: impl FnOnce() -> bool,
) -> bool {
    if !req.present {
        return false;
    }
    if req.point_given && !shown_point(cur, point.unwrap_or_default(), scale) {
        return false;
    }
    if glue.is_none() {
        return req.point_given;
    }
    req.glued && same()
}

/// shownPoint reports whether the plan point p (in the plan's units,
/// scale points each) is cur, a view point in points, as read shows
/// it in the plan's units: each coordinate equal in read's form
/// (shownLength), two decimals in points, every digit in inches.
pub(crate) fn shown_point(cur: geom::Pt, p: &[f64], scale: f64) -> bool {
    matches!(p, &[x, y] if shown_length(x, scale, cur.x) && shown_length(y, scale, cur.y))
}

/// glueUnchanged reports whether the glue req asks for on one end
/// (the begin end when begin) of the connector with stored ID shape
/// is the end's current glue in full: the Connect row names the same
/// target and connection point (or the whole shape), and the end's X
/// and Y cells already hold the glue formula vsdx would write.
pub(crate) fn glue_unchanged(
    root: Node,
    shape: u32,
    begin: bool,
    req: &EndRequest,
    cur: &EndsCurrent,
) -> bool {
    if !req.glued {
        return false;
    }
    let (target, point, whole, present) = current_glue(root, shape, begin);
    if !present
        || target != req.glue.id
        || whole != req.is_whole()
        || (!whole && point != req.glue.point)
    {
        return false;
    }
    let want = if whole {
        walk_formula(begin)
    } else {
        glue_formula(req.glue.id, req.glue.point)
    };
    let names = if begin {
        [vsdx_vsd::CELL_BEGIN_X, vsdx_vsd::CELL_BEGIN_Y]
    } else {
        [vsdx_vsd::CELL_END_X, vsdx_vsd::CELL_END_Y]
    };
    names
        .into_iter()
        .all(|name| cur.formula(name).as_ref() == Some(&want))
}

/// wholeEndView returns the cached whole-glue end of one request
/// as a view point: the midpoint of the target's box edge facing
/// other. A missing target is not_found at the glue field, an
/// unreadable target operation_failed there.
pub(crate) fn whole_end_view(
    g: &AddGlue,
    located: &BTreeMap<String, AddLocated>,
    other: geom::Pt,
    field: &str,
    height: f64,
) -> Result<geom::Pt> {
    Ok(whole_edge_view(
        glue_target(g, located, field)?,
        other,
        height,
    ))
}

/// materialiseTransform materialises every transform cell the
/// shape does not store locally (its effective origin is the
/// master) whose re-evaluated value differs from the effective
/// value, as a local F="Inh" cell. It reports whether it
/// changed anything.
pub(crate) fn materialise_transform(
    ws: &vsdx_edit::Workspace,
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    shape_addr: &str,
    tr: EndOfConnector,
) -> Result<bool> {
    let mut changed = false;
    for (name, value) in [
        (vsdx_vsd::CELL_PIN_X, tr.pin_x),
        (vsdx_vsd::CELL_PIN_Y, tr.pin_y),
        (vsdx_vsd::CELL_WIDTH, tr.width),
        (vsdx_vsd::CELL_HEIGHT, tr.height),
        (vsdx_vsd::CELL_LOC_PIN_X, tr.loc_pin_x),
        (vsdx_vsd::CELL_LOC_PIN_Y, tr.loc_pin_y),
        (vsdx_vsd::CELL_ANGLE, tr.angle),
    ] {
        let Some((cell, _)) = r
            .cell(h, &vsdx_sheet::shape_cell(name.to_string()))
            .filter(|(_, origin)| *origin == vsdx_inherit::MASTER)
        else {
            continue;
        };
        let formatted = vsdx_vsd::format_inches(value);
        if vsdx_vsd::format_inches(vsdx_vsd::number(&cell.v).unwrap_or(0.0)) == formatted {
            continue;
        }
        ws.set_cells(
            shape_addr,
            &[EditCell {
                n: name.to_string(),
                v: formatted,
                f: vsdx_vsd::FORMULA_INHERITED.to_string(),
                ..Default::default()
            }],
        )?;
        changed = true;
    }
    Ok(changed)
}

/// endRequest is one end's setEnds input: a free point, a glue to a
/// shape (point when hasPoint, whole otherwise), or "none". A point
/// with a glue is pointGiven and glued: the end is written at the
/// point and glued.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct EndRequest {
    pub(crate) free_point: bool,
    pub(crate) free_glue: bool,
    pub(crate) glued: bool,
    pub(crate) point_given: bool,
    pub(crate) glue: AddGlue,
    pub(crate) present: bool,
}

impl EndRequest {
    /// isWhole reports whether the request is whole-shape glue: a glue
    /// with no connection point.
    pub(crate) fn is_whole(&self) -> bool {
        self.glued && !self.glue.has_point
    }
}

/// parseEndRequest parses one end's from/from_glue pair into an
/// endRequest: a free point, "none", or a glue reference. A point
/// with a glue (or "none") is the point with the glue (or free).
pub(crate) fn parse_end_request(
    point: Option<&[f64]>,
    glue: Option<&String>,
    aliases: &BTreeMap<String, String>,
    page_addr: &str,
    container: u32,
    dup: i64,
    glue_field: &str,
) -> Result<EndRequest> {
    let point_given = point.is_some();
    let free = EndRequest {
        free_point: point_given,
        free_glue: !point_given,
        point_given,
        present: true,
        ..Default::default()
    };
    match glue {
        None if !point_given => Ok(EndRequest::default()),
        None => Ok(free),
        Some(raw) if raw == "none" => Ok(free),
        Some(raw) => {
            let glue = add_parse_glue(raw, aliases, page_addr, container, dup, glue_field)?;
            Ok(EndRequest {
                glued: true,
                point_given,
                glue,
                present: true,
                ..Default::default()
            })
        }
    }
}

/// endsFieldFor returns the plan field a formula refusal on one end
/// of req is reported at: the glue field when the end is glued or
/// freed with "none", otherwise the point field (from or to).
pub(crate) fn ends_field_for(req: &EndRequest, begin: bool) -> &'static str {
    match (req.glued || req.free_glue, begin) {
        (true, true) => "from_glue",
        (true, false) => "to_glue",
        (false, true) => "from",
        (false, false) => "to",
    }
}

/// endsCheckField returns the plan field a transform refusal of the
/// ends write is reported at: the first present end's field, from
/// or from_glue for the begin and to or to_glue for the end.
pub(crate) fn ends_check_field(begin_req: &EndRequest, end_req: &EndRequest) -> &'static str {
    if begin_req.present {
        ends_field_for(begin_req, true)
    } else {
        ends_field_for(end_req, false)
    }
}

/// glue_target returns the located target of g, or the refusal of a
/// missing or unreadable one at field.
pub(crate) fn glue_target<'a>(
    g: &AddGlue,
    located: &'a BTreeMap<String, AddLocated>,
    field: &str,
) -> Result<&'a AddLocated> {
    let Some(loc) = located.get(&g.target) else {
        return Err(cli::err!(
            cli::CODE_NOT_FOUND,
            field,
            "no shape {}: not found",
            g.target
        )
        .into());
    };
    if !loc.ok {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "{} has no readable transform",
            g.target
        )
        .into());
    }
    Ok(loc)
}

/// validateGlueTarget reports the missing glue target of g as
/// not_found at field, and an unreadable target as
/// operation_failed there, for a whole-shape glue whose cached end
/// is the point (no edge view is computed).
pub(crate) fn validate_glue_target(
    g: &AddGlue,
    located: &BTreeMap<String, AddLocated>,
    field: &str,
) -> Result<()> {
    glue_target(g, located, field).map(|_| ())
}

/// endOffSite reports whether the end written at point is stale
/// against its glue: a point glue farther than GlueTolerance from
/// its site, or a whole-shape glue farther than GlueTolerance
/// outside its target's box. A site or box that cannot be derived
/// is not stale.
pub(crate) fn end_off_site(
    req: &EndRequest,
    site: Option<geom::Pt>,
    point: geom::Pt,
    located: &BTreeMap<String, AddLocated>,
    height: f64,
) -> bool {
    if req.glue.has_point {
        return site.is_some_and(|site| {
            math::hypot(point.x - site.x, point.y - site.y) > vsdx_place::GLUE_TOLERANCE
        });
    }
    let Some(loc) = located.get(&req.glue.target).filter(|loc| loc.ok) else {
        return false;
    };
    let Ok(b) = vsdx_place::box_(loc.f, &loc.t, height) else {
        return false;
    };
    let Some(inv) = b.matrix().invert() else {
        return false;
    };
    let local = inv.apply(point);
    let outside = |v: f64, size: f64| {
        if v < 0.0 {
            -v
        } else if v > size {
            v - size
        } else {
            0.0
        }
    };
    math::hypot(outside(local.x, b.w), outside(local.y, b.h)) > vsdx_place::GLUE_TOLERANCE
}

/// endsCurrent reads a connector's effective cells through the
/// resolver: numbers and formulas. node, when set, is the connector's
/// Shape element, so an end bound to its group's size can be told
/// (groupSizeBound).
#[derive(Clone)]
pub(crate) struct EndsCurrent {
    pub(crate) r: Rc<vsdx_inherit::Resolver>,
    pub(crate) h: Rc<vsdx_inherit::Shape>,
    pub(crate) node: Option<Node>,
}

impl EndsCurrent {
    /// number returns the effective number of the shape-level cell name.
    pub(crate) fn number(&self, name: &str) -> Option<f64> {
        let (cell, _) = self
            .r
            .cell(Some(&self.h), &vsdx_sheet::shape_cell(name.to_string()))?;
        vsdx_vsd::number(&cell.v)
    }

    /// formula returns the effective formula of the shape-level cell
    /// name and whether it has one.
    pub(crate) fn formula(&self, name: &str) -> Option<String> {
        let (cell, _) = self
            .r
            .cell(Some(&self.h), &vsdx_sheet::shape_cell(name.to_string()))?;
        cell.has_f.then_some(cell.f.into_owned())
    }
}

/// endsCellRefusal refuses an ends write whose target end cell
/// cannot be read: the cell is named.
pub(crate) fn ends_cell_refusal(shape_addr: &str, cell: &str) -> Result<()> {
    Err(cli::err!(
        cli::CODE_OPERATION_FAILED,
        "at",
        "{shape_addr} {cell} is not stored"
    )
    .into())
}

/// walkGlueFormula is the _WALKGLUE formula prefix of a dynamic
/// connector end, which a point glue or a free end replaces
/// (edit/delete.go carries the same spelling).
pub(crate) const WALK_GLUE_FORMULA: &str = "_WALKGLUE";

/// desiredEnd builds one end's desired state: an unchanged end keeps
/// its stored coordinates, formula and Connect rows; a free point or
/// "none" frees it; a point glue writes the PAR(PNT(...)) formula;
/// a whole-shape glue writes the _WALKGLUE formula and targets the
/// whole shape. A point with a glue writes the point and the glue.
/// Begin reports whether the end is the begin. Coordinates are
/// parent inches.
#[allow(clippy::too_many_arguments)]
pub(crate) fn desired_end(
    req: &EndRequest,
    cur: &EndsCurrent,
    loc: &AddLocated,
    view: geom::Pt,
    height: f64,
    x_name: &str,
    y_name: &str,
    point_field: &str,
    begin: bool,
) -> Result<GlueEnd> {
    if !req.present || req.free_glue {
        let keep = !req.present;
        let stored = |name: &str| cur.number(name).unwrap_or(0.0);
        return Ok(GlueEnd {
            x: stored(x_name),
            y: stored(y_name),
            keep_formula: keep,
            keep_connect: keep,
            ..Default::default()
        });
    }
    let Some((x, y)) = add_view_to_parent(loc.f, view, height) else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            point_field,
            "the end cannot be placed"
        )
        .into());
    };
    let mut end = GlueEnd {
        x,
        y,
        ..Default::default()
    };
    if req.glued {
        end.glue = true;
        end.target = req.glue.id;
        if req.is_whole() {
            end.whole = true;
            end.formula = walk_formula(begin);
        } else {
            end.point = req.glue.point;
            end.formula = glue_formula(req.glue.id, req.glue.point);
        }
    }
    Ok(end)
}

/// glueFormula returns the point-glue formula of one end:
/// PAR(PNT(Sheet.Target!Connections.XPoint,Sheet.Target!Connections.YPoint)),
/// the create form of emit.ConnectorXML.
pub(crate) fn glue_formula(target: u32, point: i64) -> String {
    format!("PAR(PNT(Sheet.{target}!Connections.X{point},Sheet.{target}!Connections.Y{point}))")
}

/// isGlueFormula reports whether f is a glue formula this chunk
/// replaces: PAR(PNT(...)) or _WALKGLUE(...).
pub(crate) fn is_glue_formula(f: &str) -> bool {
    f.starts_with("PAR(PNT(") || f.starts_with(WALK_GLUE_FORMULA)
}

/// checkEndFormulas refuses writing an end whose current X or Y
/// formula is outside the allow list, is not a glue formula this
/// chunk replaces and is not bound to the connector's group's size
/// (groupSizeBound, replaced by the value), in the formula refusal
/// form at field. An end
/// whose desired value and formula already match is not written, so
/// it passes as an identity.
pub(crate) fn check_end_formulas(
    shape_addr: &str,
    field: &str,
    end: &GlueEnd,
    cur: &EndsCurrent,
    x_name: &str,
    y_name: &str,
) -> Result<()> {
    if end.keep_formula {
        return Ok(());
    }
    for (name, value) in [(x_name, end.x), (y_name, end.y)] {
        // No formula, or one that already matches, or one a value may
        // replace: nothing to refuse.
        let Some(f) = cur.formula(name).filter(|f| !f.is_empty()) else {
            continue;
        };
        if cur.number(name).unwrap_or(0.0) == value && f == end.formula {
            continue;
        }
        if vsdx_formula::allowed(&f)
            || is_glue_formula(&f)
            || group_size_bound(&cur.r, cur.node, name)
        {
            continue;
        }
        return placement_refusal(
            &cur.r,
            cur.node,
            shape_addr,
            field,
            &FormulaCell {
                name: name.to_string(),
                formula: f,
            },
        );
    }
    Ok(())
}

/// endsStale names the connector's cells (other than the ends, the
/// transform cells and the Geometry X/Y cells this write rewrites)
/// whose formula reads a moved end or transform cell, for the
/// stale-values report, or "" when there are none.
pub(crate) fn ends_stale(node: Node, shape_addr: &str) -> String {
    use vsdx_vsd::*;
    let mut out: Vec<String> = Vec::new();
    node.walk(&mut |n| {
        if out.len() >= 10
            || n.kind() != ooxml_tree::Kind::ElementNode
            || n.local() != ELEM_CELL
            || !is_main(n.space())
        {
            return true;
        }
        let name = attr_of(n, "N");
        let rewritten = [
            CELL_BEGIN_X,
            CELL_BEGIN_Y,
            CELL_END_X,
            CELL_END_Y,
            CELL_PIN_X,
            CELL_PIN_Y,
            CELL_WIDTH,
            CELL_HEIGHT,
            CELL_LOC_PIN_X,
            CELL_LOC_PIN_Y,
            CELL_ANGLE,
            "X",
            "Y",
        ];
        if rewritten.contains(&name.as_str()) {
            return true;
        }
        let f = attr_of(n, "F");
        if [
            "BeginX", "BeginY", "EndX", "EndY", "PinX", "PinY", "Width", "Angle",
        ]
        .into_iter()
        .any(|r| f.contains(r))
        {
            out.push(format!("{shape_addr} {name}"));
        }
        true
    });
    if out.is_empty() {
        return String::new();
    }
    out.join(", ") + " left stale"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_end_requests() {
        let parse = |point: Option<&[f64]>, glue: Option<&str>| {
            let glue = glue.map(String::from);
            parse_end_request(
                point,
                glue.as_ref(),
                &BTreeMap::new(),
                "page0",
                0,
                1,
                "from_glue",
            )
            .unwrap()
        };
        let p: &[f64] = &[1.0, 2.0];
        assert_eq!(parse(None, None), EndRequest::default());
        assert_eq!(
            parse(Some(p), None),
            EndRequest {
                free_point: true,
                point_given: true,
                present: true,
                ..Default::default()
            }
        );
        assert_eq!(parse(Some(p), Some("none")), parse(Some(p), None));
        assert_eq!(
            parse(None, Some("none")),
            EndRequest {
                free_glue: true,
                present: true,
                ..Default::default()
            }
        );
        let whole = parse(None, Some("s2"));
        assert!(whole.is_whole() && !whole.point_given);
        let point = parse(Some(p), Some("s2:3"));
        assert!(point.glued && point.point_given && !point.is_whole() && point.glue.point == 3);
        assert_eq!(ends_check_field(&whole, &point), "from_glue");
        assert_eq!(
            ends_check_field(&EndRequest::default(), &parse(Some(p), None)),
            "to"
        );
    }

    #[test]
    fn spells_glue() {
        let f = glue_formula(12, 3);
        assert_eq!(
            f,
            "PAR(PNT(Sheet.12!Connections.X3,Sheet.12!Connections.Y3))"
        );
        assert!(is_glue_formula(&f) && is_glue_formula(&walk_formula(true)));
        assert!(!is_glue_formula("GUARD(1)"));
    }

    #[test]
    fn measures_whole_glue_from_the_box() {
        let t = vsdx_place::Transform {
            pin_x: 2.0,
            pin_y: 2.0,
            width: 2.0,
            height: 1.0,
            loc_pin_x: 1.0,
            loc_pin_y: 0.5,
            ..Default::default()
        };
        let located = BTreeMap::from([(
            "page0/s2".to_string(),
            AddLocated {
                t,
                f: vsdx_place::page(),
                ok: true,
                ..Default::default()
            },
        )]);
        let req = EndRequest {
            glued: true,
            glue: AddGlue {
                target: "page0/s2".into(),
                id: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        let off = |x: f64, y: f64| end_off_site(&req, None, geom::Pt { x, y }, &located, 11.0);
        assert!(!off(144.0, 648.0));
        assert!(!off(216.4, 648.0));
        assert!(off(217.0, 648.0));
        assert!(off(144.0, 600.0));
    }
}
