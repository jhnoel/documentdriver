use crate::*;
use std::collections::BTreeMap;
use std::rc::Rc;

impl ObjectUngroupSpec {
    /// Run implements object.ungroup: it moves the children of the group at
    /// At into the group's container where the group stood, in paint
    /// order, and removes the group. Each child keeps its place on the
    /// page: a 2-D child's PinX, PinY, Width, Height, Angle, FlipX and
    /// FlipY are rewritten from the box read shows (place.Box in the
    /// group, place.Unplace in the container), a 1-D child's BeginX,
    /// BeginY, EndX and EndY from its end points; a formula on the group
    /// (Sheet.<group>!...) is dropped, a constant one replaced, and any
    /// other kept (an inherited one as F="Inh"). A shape that is not a
    /// group, a master instance, a group with text, shape data or a comment (which
    /// would be deleted) and a group a Connect row names are refused with
    /// operation_failed at at. Changed: the children; deleted: the group.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let addr = resolve_alias(&self.at, aliases, "at")?;
        target_refusal(ws, &addr, "at", true)?;
        inherited_sub_shape_refusal(ws, &addr, "at")?;
        let failed = |msg: String| {
            gostd::Error::from(cli::Error::new(cli::CODE_OPERATION_FAILED, "at", msg))
        };
        let d = ws.doc();
        if d.kind.get() == vsdx_doc::STENCIL {
            return Err(failed(format!(
                "{addr} is in a stencil: stencils cannot be edited"
            )));
        }
        let Ok(a) = vsdx_vsd::parse(&addr) else {
            return Err(failed(format!("{addr} is not a shape address")));
        };
        let page_addr = vsdx_vsd::page_id(a.container, a.page_dup);
        let r = vsdx_inherit::new(&d);
        scaled_refusal(&r, Some(&d), a.container, a.page_dup, &page_addr, "at")?;
        let st = load_style_shape(ws, &a, &addr)?;
        let Some(node) = st
            .node
            .filter(|n| n.attr("Type").as_deref() == Some(vsdx_vsd::SHAPE_TYPE_GROUP))
        else {
            return Err(failed(format!("{addr} is not a group")));
        };
        if node.attr("Master").is_some() {
            return Err(failed(format!(
                "{addr} is a master instance: its sub-shapes come from the master"
            )));
        }
        if st.res.text(st.shape.as_deref()).0.is_some() {
            return Err(failed(format!(
                "{addr} has text, which ungrouping would delete: text.set it to \"\" or move it to a child first"
            )));
        }
        if !st
            .res
            .rows(st.shape.as_deref(), vsdx_vsd::SECTION_PROPERTY)
            .is_empty()
        {
            return Err(failed(format!(
                "{addr} has shape data, which ungrouping would delete"
            )));
        }
        let pg = add_load_page(ws, &st.res, a.container, a.page_dup)?;
        // The group and its children are located before they move.
        let mut wanted: BTreeMap<String, bool> = BTreeMap::from([(addr.clone(), true)]);
        for g in node.elements_seq() {
            if g.local() != vsdx_vsd::ELEM_SHAPES {
                continue;
            }
            for c in g.elements_seq() {
                if c.local() != vsdx_vsd::ELEM_SHAPE || vsdx_vsd::deleted(c) {
                    continue;
                }
                if c.attr("ID")
                    .is_some_and(|id| gostd::strconv::parse_uint(&id, 10, 32).is_ok())
                {
                    let child = ws
                        .shape_addr(&a, c)
                        .or_else(|e| move_edit_error(&e).and(Err(e)))?;
                    wanted.insert(child, true);
                }
            }
        }
        let located = add_locate(ws, &pg, &page_addr, &wanted, &st.res);
        let Some(gloc) = located.get(&addr).filter(|l| l.ok) else {
            return Err(failed(format!(
                "{addr}: its transform is not derived, so it cannot be ungrouped"
            )));
        };
        let outer = gloc.f;
        // An unturned, unflipped group moves its children by its corner
        // alone: they are moved in exact decimals.
        let corner = group_origin_of(&st, &gloc.t);
        let mut children = match ws.ungroup(&addr) {
            Ok(children) => children,
            Err(e) if e.is(&vsdx_edit::err_glued()) => {
                return Err(failed(format!(
                    "{addr} is named by a Connect row (glued to or from); ungrouping would leave that glue pointing at nothing"
                )));
            }
            Err(e) if e.is(&vsdx_edit::err_commented()) => {
                return Err(failed(format!(
                    "{addr} has a comment, which ungrouping would delete"
                )));
            }
            Err(e) if e.is(&vsdx_edit::err_not_found()) => {
                return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "{e}").into());
            }
            Err(e) => return move_edit_error(&e).and(Err(e)),
        };
        let mut rewrites: Vec<Vec<vsdx_edit::EditCell>> = Vec::new();
        for ch in &mut children {
            let Some((loc, node)) = located
                .get(ch)
                .filter(|l| l.ok)
                .and_then(|l| Some((l, l.node?)))
            else {
                return Err(failed(format!(
                    "{addr}: the transform of its child {ch} is not derived"
                )));
            };
            // A repeated ID can have another duplicate number without the
            // group.
            *ch = ws
                .shape_addr(&a, node)
                .or_else(|e| move_edit_error(&e).and(Err(e)))?;
            let ca = vsdx_vsd::parse(ch).map_err(|e| cli::err!(cli::CODE_INTERNAL, "", "{e}"))?;
            let cst = load_shape_sheet(ws, &ca, ch)?;
            let cells = ungroup_cells(&cst, loc, outer, pg.height, a.shape, corner.as_ref())
                .map_err(|e| failed(format!("{addr}: child {ch}: {e}")))?;
            rewrites.push(cells);
        }
        for (at, cells) in children.iter().zip(rewrites) {
            ws.set_cells(at, &cells).or_else(|e| move_edit_error(&e))?;
        }
        Ok((String::new(), children, vec![addr], String::new()))
    }
}

/// groupOriginOf returns the exact corner of the group st whose
/// transform is t (groupOrigin over its stored PinX, PinY, LocPinX and
/// LocPinY), and false when it is turned, flipped or a value is not
/// stored as a plain decimal.
pub(crate) fn group_origin_of(st: &StyleShape, t: &vsdx_place::Transform) -> Option<[String; 2]> {
    let v = |name| style_stored_cell(st, name);
    let (pin_x, pin_y) = (v(vsdx_vsd::CELL_PIN_X)?, v(vsdx_vsd::CELL_PIN_Y)?);
    let (loc_x, loc_y) = (v(vsdx_vsd::CELL_LOC_PIN_X)?, v(vsdx_vsd::CELL_LOC_PIN_Y)?);
    group_origin(t, &pin_x, &pin_y, &loc_x, &loc_y)
}

/// ungroupCells returns the place cells of the child cst (located at
/// loc inside a group of stored ID gid) for the same place in the
/// group's container frame outer, as Run describes. With corner, the
/// exact corner of an unturned, unflipped group (groupOriginOf), the
/// child moves by it alone: its position cells are its stored values
/// plus the corner in exact decimals and its size, angle and flips keep
/// their stored values (ungroupExact), so a object.group then
/// object.ungroup restores them byte for byte.
pub(crate) fn ungroup_cells(
    cst: &StyleShape,
    loc: &AddLocated,
    outer: vsdx_place::Frame,
    page_h: f64,
    gid: u32,
    corner: Option<&[String; 2]>,
) -> std::result::Result<Vec<vsdx_edit::EditCell>, gostd::Error> {
    if let Some(cells) = corner.and_then(|corner| ungroup_exact(cst, gid, corner)) {
        return Ok(cells);
    }
    let put = |(name, v): (&str, f64)| ungroup_cell(cst, name, &vsdx_vsd::format_inches(v), gid);
    if let Some(bx) = style_number_cell(cst, vsdx_vsd::CELL_BEGIN_X) {
        let number = |name| style_number_cell(cst, name).unwrap_or(0.0);
        let by = number(vsdx_vsd::CELL_BEGIN_Y);
        let (ex, ey) = (number(vsdx_vsd::CELL_END_X), number(vsdx_vsd::CELL_END_Y));
        let bv = vsdx_place::point(loc.f, bx, by, page_h);
        let ev = vsdx_place::point(loc.f, ex, ey, page_h);
        let begin = add_view_to_parent(outer, bv, page_h);
        let end = add_view_to_parent(outer, ev, page_h);
        let (Some((nbx, nby)), Some((nex, ney))) = (begin, end) else {
            return Err(gostd::errors::new(
                "the group's container frame has no inverse",
            ));
        };
        // The pin follows the ends.
        let pin = vsdx_place::point(loc.f, loc.t.pin_x, loc.t.pin_y, page_h);
        let (px, py) = add_view_to_parent(outer, pin, page_h).unwrap_or_default();
        let cells = [
            (vsdx_vsd::CELL_BEGIN_X, nbx),
            (vsdx_vsd::CELL_BEGIN_Y, nby),
            (vsdx_vsd::CELL_END_X, nex),
            (vsdx_vsd::CELL_END_Y, ney),
            (vsdx_vsd::CELL_PIN_X, px),
            (vsdx_vsd::CELL_PIN_Y, py),
        ];
        return Ok(cells.into_iter().map(put).collect());
    }
    let b = vsdx_place::box_(loc.f, &loc.t, page_h)?;
    // Unplace takes the LocPin as a fraction of the box.
    let lx = if loc.t.width != 0.0 {
        loc.t.loc_pin_x / loc.t.width
    } else {
        0.5
    };
    let ly = if loc.t.height != 0.0 {
        loc.t.loc_pin_y / loc.t.height
    } else {
        0.5
    };
    let t = vsdx_place::unplace(outer, b, page_h, lx, ly)?;
    let moved = [
        (vsdx_vsd::CELL_PIN_X, t.pin_x),
        (vsdx_vsd::CELL_PIN_Y, t.pin_y),
        (vsdx_vsd::CELL_WIDTH, t.width),
        (vsdx_vsd::CELL_HEIGHT, t.height),
        (vsdx_vsd::CELL_ANGLE, t.angle),
    ];
    let mut cells: Vec<vsdx_edit::EditCell> = moved.into_iter().map(put).collect();
    for (name, on) in [
        (vsdx_vsd::CELL_FLIP_X, t.flip_x),
        (vsdx_vsd::CELL_FLIP_Y, t.flip_y),
    ] {
        let v = if on { "1" } else { "0" };
        if style_stored_cell(cst, name).as_deref() != Some(v) {
            cells.push(vsdx_edit::EditCell {
                n: name.to_string(),
                v: v.to_string(),
                ..Default::default()
            });
        }
    }
    Ok(cells)
}

/// ungroupExact returns the place cells of the child cst of an
/// unturned, unflipped group of stored ID gid whose local space has its
/// corner at corner (stored decimals) in the container: BeginX, EndX
/// and PinX (BeginY, EndY, PinY) are the stored values plus corner[0]
/// (corner[1]) in exact decimals; Width, Height and Angle keep their
/// stored values (the group neither scales nor turns them); formulas
/// as ungroupCells handles them. ok is false when a cell it needs is
/// not a plain decimal, and the caller computes in floats.
pub(crate) fn ungroup_exact(
    cst: &StyleShape,
    gid: u32,
    corner: &[String; 2],
) -> Option<Vec<vsdx_edit::EditCell>> {
    // Each cell and its axis in corner (None: kept).
    let moves: &[(&str, Option<usize>)] =
        if style_number_cell(cst, vsdx_vsd::CELL_BEGIN_X).is_some() {
            &[
                (vsdx_vsd::CELL_BEGIN_X, Some(0)),
                (vsdx_vsd::CELL_BEGIN_Y, Some(1)),
                (vsdx_vsd::CELL_END_X, Some(0)),
                (vsdx_vsd::CELL_END_Y, Some(1)),
                (vsdx_vsd::CELL_PIN_X, Some(0)),
                (vsdx_vsd::CELL_PIN_Y, Some(1)),
            ]
        } else {
            &[
                (vsdx_vsd::CELL_PIN_X, Some(0)),
                (vsdx_vsd::CELL_PIN_Y, Some(1)),
                (vsdx_vsd::CELL_WIDTH, None),
                (vsdx_vsd::CELL_HEIGHT, None),
                (vsdx_vsd::CELL_ANGLE, None),
            ]
        };
    let mut cells = Vec::with_capacity(moves.len());
    for &(name, axis) in moves {
        let sv = style_stored_cell(cst, name).filter(|sv| plain_decimal(sv))?;
        let v = match axis {
            Some(axis) => exact_shift(&sv, &corner[axis], "0")?,
            None => sv,
        };
        cells.push(ungroup_cell(cst, name, &v, gid));
    }
    Some(cells)
}

/// ungroupCell is the cell name of the child cst with stored value v
/// after ungrouping from the group of stored ID gid: a formula on the
/// group (Sheet.<gid>!...) or a constant one is dropped, any other kept
/// (an inherited one as F="Inh"), and the stored unit kept.
pub(crate) fn ungroup_cell(cst: &StyleShape, name: &str, v: &str, gid: u32) -> vsdx_edit::EditCell {
    let (f, origin) = text_cell_formula(cst, name);
    let f = if group_scale_formula(&f, gid).is_some() || f.is_empty() || vsdx_formula::allowed(&f) {
        String::new()
    } else if origin == vsdx_inherit::LOCAL {
        f
    } else {
        vsdx_vsd::FORMULA_INHERITED.to_string()
    };
    vsdx_edit::EditCell {
        n: name.to_string(),
        v: v.to_string(),
        u: stored_unit(cst, name).unwrap_or_default(),
        f,
        ..Default::default()
    }
}
