use crate::*;
use ooxml_tree::{Kind, Node};
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_edit::{ConnectorEnds, EditCell, GlueEnd, Unreadable};
use vsdx_inherit::{Resolver, Shape};
use vsdx_sheet::shape_cell;
use vsdx_vsd as vsd;

impl ObjectMoveSpec {
    /// Run applies object.move: it resolves at through aliases, refuses
    /// stencils, converts dx, dy from the plan's units (view points, y
    /// down) to the parent's inches through the frame's inverse, and moves
    /// the shape. A 2-D shape moves by PinX and PinY; a 1-D shape (chunk
    /// CC2) moves its free ends by the delta (a glued end keeps its glue
    /// and position; both ends glued is operation_failed), re-evaluates
    /// its transform cells over the closed evaluator and rewrites
    /// Geometry1 as for a free end. A group moves as one: only its own
    /// cells change, its children's cells are untouched. A cell outside
    /// the decision (c) allow list is refused with operation_failed
    /// naming the cell and its formula, except a 1-D derived cell whose
    /// formula is CC1-evaluable and a group member's cell bound to its
    /// group's size (groupSizeBound), which gets the value with the
    /// formula replaced. A dynamic connector move reports
    /// stale-values "<address> route". Connector ends point-glued to the
    /// moved shape (or, for a group, to a shape inside it) follow it onto
    /// their sites' new positions (followGlue), and the connectors appear
    /// in changed; an end followGlue cannot move is left where it was and
    /// named in the stale detail with its reason, so apply asks Visio to
    /// recalculate. A zero move, and any move whose stored cells already
    /// show the new values, writes nothing.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        units: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let shape_addr = resolve_shape(&self.at, aliases)?;
        if !self.dx.is_finite() {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "dx",
                "dx must hold finite numbers"
            )
            .into());
        }
        if !self.dy.is_finite() {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "dy",
                "dy must hold finite numbers"
            )
            .into());
        }
        let scale = if units == "in" {
            vsd::POINTS_PER_INCH as f64
        } else {
            1.0
        };
        let (dx_pt, dy_pt) = (self.dx * scale, self.dy * scale);
        let d = vsdx_doc::open(&ws.package())
            .map_err(|err| cli::err!(cli::CODE_INTERNAL, "", "{err}"))?;
        if d.kind.get() == vsdx_doc::STENCIL {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} is in a stencil: stencils cannot be edited"
            )
            .into());
        }
        let a =
            vsd::parse(&shape_addr).map_err(|err| cli::err!(cli::CODE_NOT_FOUND, "at", "{err}"))?;
        let r = vsdx_inherit::new(&d);
        let page_addr = vsd::page_id(a.container, a.page_dup);
        let pg = add_load_page(ws, &r, a.container, a.page_dup)?;
        let wanted = BTreeMap::from([(shape_addr.clone(), true)]);
        let located = add_locate(ws, &pg, &page_addr, &wanted, &r);
        let Some(loc) = located.get(&shape_addr) else {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                "at",
                "no shape {shape_addr}: not found"
            )
            .into());
        };
        if dx_pt == 0.0 && dy_pt == 0.0 {
            return Ok(Default::default());
        }
        let no_transform = || {
            cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} has no readable transform"
            )
        };
        if !loc.ok {
            return Err(no_transform().into());
        }
        let Some(node) = pg.shape(ws, &a) else {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                "at",
                "no shape {shape_addr}: not found"
            )
            .into());
        };
        node_refusal(&r, node, &shape_addr, "at", true)?;
        scaled_refusal(&r, Some(&d), a.container, a.page_dup, &page_addr, "at")?;
        if !move_ancestors_ok(&r, node) {
            return Err(no_transform().into());
        }
        let h = text_shape_of(node);
        let not_placed = || {
            cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} cannot be placed"
            )
        };
        let (x0, y0) =
            add_view_to_parent(loc.f, geom::Pt::default(), pg.height).ok_or_else(not_placed)?;
        let (x1, y1) = add_view_to_parent(loc.f, geom::Pt { x: dx_pt, y: dy_pt }, pg.height)
            .ok_or_else(not_placed)?;
        let (delta_x, delta_y) = (x1 - x0, y1 - y0);
        if r.cell(Some(&h), &shape_cell(vsd::CELL_BEGIN_X)).is_some() {
            let (changed, stale) =
                move_connector(ws, &r, &d, &h, node, &a, &pg, delta_x, delta_y, &shape_addr)?;
            if !changed {
                return Ok(Default::default());
            }
            return Ok((String::new(), vec![shape_addr], Vec::new(), stale));
        }
        let wants = move_wants(&r, Some(&h), &loc.t, delta_x, delta_y, &shape_addr)?;
        let mut cells = Vec::new();
        for want in wants {
            if !placeable(&[want.value]) {
                return place_refusal(&shape_addr, move_field(&want.name))
                    .map(|()| Default::default());
            }
            let formatted = vsd::format_inches(want.value);
            if want.present
                && vsd::number(&want.cell.v).is_some_and(|old| vsd::format_inches(old) == formatted)
            {
                continue;
            }
            if let Some(c) = move_refused(&want)
                && !group_size_bound(&r, node, &want.name)
            {
                return placement_refusal(&r, node, &shape_addr, "at", &c)
                    .map(|()| Default::default());
            }
            cells.push(EditCell {
                n: want.name,
                v: formatted,
                ..Default::default()
            });
        }
        if cells.is_empty() {
            return Ok(Default::default());
        }
        let moved_ends = match ws.move_shape(&shape_addr, &cells) {
            Ok(ends) => ends,
            Err(err) => return move_edit_error(&err).map(|()| Default::default()),
        };
        let (followed, stale) = follow_glue(ws, &page_addr, &moved_ends, &[])?;
        let mut changed = vec![shape_addr];
        changed.extend(followed);
        Ok((String::new(), changed, Vec::new(), stale))
    }
}

/// moveConnector moves the 1-D shape node: its free ends move by
/// deltaX, deltaY (parent inches) while a glued end keeps its glue
/// and position (both ends glued is operation_failed at at). The
/// transform cells are re-evaluated and Geometry1 rewritten as
/// for a free end; a dynamic move reports route stale.
#[allow(clippy::too_many_arguments)]
pub(crate) fn move_connector(
    ws: &vsdx_edit::Workspace,
    r: &Rc<Resolver>,
    d: &vsdx_doc::Document,
    h: &Rc<Shape>,
    node: Node,
    a: &vsd::Address,
    pg: &AddPage,
    delta_x: f64,
    delta_y: f64,
    shape_addr: &str,
) -> std::result::Result<(bool, String), gostd::Error> {
    check_connector_editable(r, Some(h), shape_addr, "at")?;
    let cur = EndsCurrent {
        r: r.clone(),
        h: h.clone(),
        node: Some(node),
    };
    let mut ends = [0.0; 4];
    for (end, name) in ends.iter_mut().zip([
        vsd::CELL_BEGIN_X,
        vsd::CELL_BEGIN_Y,
        vsd::CELL_END_X,
        vsd::CELL_END_Y,
    ]) {
        match cur.number(name) {
            Some(v) => *end = v,
            None => return ends_cell_refusal(shape_addr, name).map(|()| Default::default()),
        }
    }
    let [begin_x, begin_y, end_x, end_y] = ends;
    let (begin_glued, end_glued) = pg
        .root
        .map(|root| is_glued_ends(root, a.shape, r, Some(h)))
        .unwrap_or_default();
    if begin_glued && end_glued {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{shape_addr} has both ends glued: set from_glue or to_glue to none first"
        )
        .into());
    }
    let (mut new_begin_x, mut new_begin_y) = (begin_x, begin_y);
    let (mut new_end_x, mut new_end_y) = (end_x, end_y);
    if !begin_glued {
        (new_begin_x, new_begin_y) = (begin_x + delta_x, begin_y + delta_y);
    }
    if !end_glued {
        (new_end_x, new_end_y) = (end_x + delta_x, end_y + delta_y);
    }
    if !placeable(&[new_begin_x, new_end_x]) {
        return place_refusal(shape_addr, "dx").map(|()| Default::default());
    }
    if !placeable(&[new_begin_y, new_end_y]) {
        return place_refusal(shape_addr, "dy").map(|()| Default::default());
    }
    let begin_end = GlueEnd {
        x: new_begin_x,
        y: new_begin_y,
        keep_formula: begin_glued,
        keep_connect: begin_glued,
        ..Default::default()
    };
    let end_end = GlueEnd {
        x: new_end_x,
        y: new_end_y,
        keep_formula: end_glued,
        keep_connect: end_glued,
        ..Default::default()
    };
    if !begin_glued {
        check_end_formulas(
            shape_addr,
            "at",
            &begin_end,
            &cur,
            vsd::CELL_BEGIN_X,
            vsd::CELL_BEGIN_Y,
        )?;
    }
    if !end_glued {
        check_end_formulas(
            shape_addr,
            "at",
            &end_end,
            &cur,
            vsd::CELL_END_X,
            vsd::CELL_END_Y,
        )?;
    }
    let tr = eval_transform(
        r,
        Some(h),
        shape_addr,
        "at",
        new_begin_x,
        new_begin_y,
        new_end_x,
        new_end_y,
    )?;
    let ends = ConnectorEnds {
        begin: begin_end,
        end: end_end,
        pin_x: tr.pin_x,
        pin_y: tr.pin_y,
        width: tr.width,
        height: tr.height,
        loc_pin_x: tr.loc_pin_x,
        loc_pin_y: tr.loc_pin_y,
        angle: tr.angle,
    };
    let mut changed = match ws.set_connector_ends(shape_addr, &ends) {
        Ok(changed) => changed,
        Err(err) => return move_edit_error(&err).map(|()| Default::default()),
    };
    let part = connector_page_part(ws, d, a)?;
    if materialise_transform(ws, r, Some(h), shape_addr, tr)? {
        changed = true;
    }
    if write_geometry1(
        ws,
        &part,
        shape_addr,
        node,
        is_line_transform(r, Some(h)),
        tr,
        new_begin_y,
        new_end_y,
    )? {
        changed = true;
    }
    if !changed {
        return Ok((false, String::new()));
    }
    let mut stale = String::new();
    if new_begin_x != begin_x || new_begin_y != begin_y || new_end_x != end_x || new_end_y != end_y
    {
        stale = if is_dynamic_connector(r, Some(h)) {
            format!("{shape_addr} route")
        } else {
            ends_stale(node, shape_addr)
        };
    }
    Ok((true, stale))
}

/// moveAncestorsOK reports whether every group ancestor of node has a
/// readable effective transform, so the frame addLocate gave the
/// shape is the frame of its real parent chain.
pub(crate) fn move_ancestors_ok(r: &vsdx_inherit::Resolver, node: Node) -> bool {
    let mut next = node.parent();
    while let Some(p) = next {
        next = p.parent();
        if p.kind() != Kind::ElementNode || p.local() != vsd::ELEM_SHAPE || !vsd::is_main(p.space())
        {
            continue;
        }
        if add_transform(r, Some(&text_shape_of(p))).is_none() {
            return false;
        }
    }
    true
}

/// moveWant is one cell a move would write: its name, its new value in
/// parent inches, and the effective cell it would replace.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MoveWant {
    pub(crate) name: String,
    pub(crate) value: f64,
    pub(crate) cell: vsdx_sheet::SheetCell,
    pub(crate) present: bool,
}

/// moveWants returns the cells a move by deltaX, deltaY (parent
/// inches) would write, in check order: for a 1-D shape the ends then
/// the derived transform cells, for a 2-D shape the pin.
pub(crate) fn move_wants(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    t: &vsdx_place::Transform,
    delta_x: f64,
    delta_y: f64,
    shape_addr: &str,
) -> std::result::Result<Vec<MoveWant>, gostd::Error> {
    let ends = [
        vsd::CELL_BEGIN_X,
        vsd::CELL_BEGIN_Y,
        vsd::CELL_END_X,
        vsd::CELL_END_Y,
    ]
    .map(|name| move_number(r, h, name));
    if ends.iter().any(Option::is_some) {
        let [
            Some((begin_x, begin_x_cell, true)),
            Some((begin_y, begin_y_cell, true)),
            Some((end_x, end_x_cell, true)),
            Some((end_y, end_y_cell, true)),
        ] = ends
        else {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} has no readable ends"
            )
            .into());
        };
        let (new_begin_x, new_begin_y) = (begin_x + delta_x, begin_y + delta_y);
        let (new_end_x, new_end_y) = (end_x + delta_x, end_y + delta_y);
        let (pin_x, pin_y, width, angle, ok) =
            vsdx_formula::one_d(new_begin_x, new_begin_y, new_end_x, new_end_y);
        if !ok {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} cannot be placed: its ends coincide"
            )
            .into());
        }
        let end = |name: &str, value: f64, cell: vsdx_sheet::SheetCell| MoveWant {
            name: name.to_string(),
            value,
            cell,
            present: true,
        };
        return Ok(vec![
            end(vsd::CELL_BEGIN_X, new_begin_x, begin_x_cell),
            end(vsd::CELL_BEGIN_Y, new_begin_y, begin_y_cell),
            end(vsd::CELL_END_X, new_end_x, end_x_cell),
            end(vsd::CELL_END_Y, new_end_y, end_y_cell),
            move_want_of(r, h, vsd::CELL_PIN_X, pin_x),
            move_want_of(r, h, vsd::CELL_PIN_Y, pin_y),
            move_want_of(r, h, vsd::CELL_WIDTH, width),
            move_want_of(r, h, vsd::CELL_ANGLE, angle),
        ]);
    }
    Ok(vec![
        move_want_of(r, h, vsd::CELL_PIN_X, t.pin_x + delta_x),
        move_want_of(r, h, vsd::CELL_PIN_Y, t.pin_y + delta_y),
    ])
}

/// moveNumber returns the effective number of one shape-level cell,
/// the cell itself, and whether it is a number; None when it is absent.
pub(crate) fn move_number(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    name: &str,
) -> Option<(f64, vsdx_sheet::SheetCell, bool)> {
    let (cell, _) = r.cell(h, &shape_cell(name.to_string()))?;
    let v = vsd::number(&cell.v);
    Some((v.unwrap_or_default(), cell, v.is_some()))
}

/// moveWantOf returns the want to write name with value, with the
/// effective cell of name.
pub(crate) fn move_want_of(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    name: &str,
    value: f64,
) -> MoveWant {
    let (cell, present) =
        move_number(r, h, name).map_or_else(Default::default, |(_, cell, _)| (cell, true));
    MoveWant {
        name: name.to_string(),
        value,
        cell,
        present,
    }
}

/// moveRefused reports whether writing want's cell is outside the
/// allow list: its effective formula must be on the decision (c) list
/// (formula.Allowed), or, for a derived 1-D transform cell, the
/// formula formula.OneD derives it from. It returns the cell for
/// the formula refusal form.
pub(crate) fn move_refused(want: &MoveWant) -> Option<FormulaCell> {
    if !want.present {
        return None;
    }
    let f = &*want.cell.f;
    if vsdx_formula::allowed(f) {
        return None;
    }
    let derived = match want.name.as_str() {
        vsd::CELL_PIN_X => f == "(BeginX+EndX)/2",
        vsd::CELL_PIN_Y => f == "(BeginY+EndY)/2",
        vsd::CELL_WIDTH => f == "SQRT((EndX-BeginX)^2+(EndY-BeginY)^2)",
        vsd::CELL_ANGLE => f == "ATAN2(EndY-BeginY,EndX-BeginX)",
        _ => false,
    };
    (!derived).then(|| FormulaCell {
        name: want.name.clone(),
        formula: f.to_string(),
    })
}

/// moveEditError maps an edit.MoveShape error to the op's error: a
/// not-found or unreadable error stays as it is, anything else is
/// internal.
pub(crate) fn move_edit_error(err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    if err.is(&vsdx_edit::err_not_found()) || err.find::<Unreadable>().is_some() {
        return Err(err.clone());
    }
    Err(cli::err!(cli::CODE_INTERNAL, "", "{err}").into())
}
