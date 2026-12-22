use crate::*;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use vsdx_edit::EditCell;
use vsdx_sheet::shape_cell;
use vsdx_vsd as vsd;

/// setTransform applies the transform fields of s (box, rot, flip_h and
/// flip_v) to the shape at s.At, which it resolves through aliases, and
/// returns the changed address when it wrote anything. The desired view
/// box is the shape's current box with the given fields replaced, and
/// place.Unplace inverts it in the shape's parent frame, preserving the
/// shape's LocPin fractions. It writes PinX, PinY, Width, Height, Angle,
/// FlipX and FlipY (and LocPinX and LocPinY when their effective formula
/// is an allowed constant, so a constant LocPin scales with the size),
/// then runs edit.RecomputeShape over the written cells so dependents
/// in the closed grammar (LocPin formulas, Geometry and Connections
/// rows) are rewritten, materialising master dependents as
/// F="Inh". A LocPin the master (or a style) holds as an evaluable
/// dependent is materialised directly as F="Inh" with its new value,
/// whatever its unit, so a RecomputeShape failure on another
/// dependent cannot leave it stale and the box wrong; a master-held
/// LocPin whose formula is not evaluable is refused instead. A cell
/// outside formula.Allowed is refused with operation_failed at the
/// field written (box, rot, flip_h or flip_v), in the formula refusal
/// form, before anything is written, except a group member's cell
/// bound to its group's size (groupSizeBound), which gets the value
/// with the formula replaced. A 1-D shape, whose transform is
/// its ends, is operation_failed at at. A resized group then scales
/// its children bound to its size (scaleGroupChildren; only when Width
/// or Height was written, so a moved group's children are not
/// rewritten), and last the
/// connector ends point-glued to the shape or to a shape inside it
/// follow onto their sites' new positions (followGlue). Changed is
/// the shape, the scaled children and the followed connectors. Stale
/// names dependents RecomputeShape left stale (a scaled child whose
/// dependents cannot be recomputed refuses the op instead) and
/// the connector ends followGlue left where they were, for apply's
/// stale-values report. A component (x, y, width, height, rot, a
/// flip) equal to the one read shows, compared in read's form, is
/// unchanged: the box the shape's stored cells give keeps its value,
/// a cell the changed components do not move is not written whatever
/// it stores, and a write with no changed component writes nothing
/// (ruling D12).
pub(crate) fn set_transform(
    ws: &Rc<vsdx_edit::Workspace>,
    s: &ObjectSetSpec,
    aliases: &std::collections::BTreeMap<String, String>,
    units: &str,
) -> std::result::Result<(Vec<String>, String), gostd::Error> {
    if s.box_.is_none() && s.rot.is_none() && s.flip_h.is_none() && s.flip_v.is_none() {
        return Ok(Default::default());
    }
    if s.box_.as_ref().is_some_and(|b| !add_finite(b)) {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "box",
            "box must hold finite numbers"
        )
        .into());
    }
    if s.rot.is_some_and(|rot| !rot.is_finite()) {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "rot",
            "rot must hold finite numbers"
        )
        .into());
    }
    let shape_addr = resolve_shape(&s.at, aliases)?;
    let a = vsd::parse(&shape_addr).map_err(|err| cli::err!(cli::CODE_NOT_FOUND, "at", "{err}"))?;
    let d = vsdx_doc::open(&ws.package())?;
    if d.kind.get() == vsdx_doc::STENCIL {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{shape_addr} is in a stencil: stencils cannot be edited"
        )
        .into());
    }
    let r = vsdx_inherit::new(&d);
    let pg = add_load_page(ws, &r, a.container, a.page_dup)?;
    let page_addr = vsd::page_id(a.container, a.page_dup);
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
    // The box, rot and flips read shows sent back write nothing
    // (CC4, ruling D12), before the refusals of a write: a scaled
    // page, a 1-D shape, a box read shows with a width or height
    // that is not positive (a connector drawn right to left, a
    // shape of zero height).
    if let Ok(shown) = vsdx_place::box_(loc.f, &loc.t, pg.height)
        && transform_want_box(shown, s, units).is_none()
    {
        return Ok(Default::default());
    }
    if s.box_.as_ref().is_some_and(|b| !box_ok(b)) {
        return Err(cli::err!(cli::CODE_INVALID_OPERATION, "box", "{BOX_RULE}").into());
    }
    if ![loc.t.width, loc.t.height].iter().all(|&v| v > 0.0) {
        return Err(no_transform().into());
    }
    let field = transform_field(s);
    scaled_refusal(&r, Some(&d), a.container, a.page_dup, &page_addr, &field)?;
    let h = text_shape_of(node);
    if r.cell(Some(&h), &shape_cell(vsd::CELL_BEGIN_X)).is_some() {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{shape_addr} is a 1-D shape: box, rot and flips apply to a 2-D shape"
        )
        .into());
    }
    if !move_ancestors_ok(&r, node) {
        return Err(no_transform().into());
    }
    let cur_box = vsdx_place::box_(loc.f, &loc.t, pg.height).map_err(|err| {
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{shape_addr} cannot be placed: {err}"
        )
    })?;
    let want = transform_want_box(cur_box, s, units).unwrap_or(cur_box);
    let loc_x = loc.t.loc_pin_x / loc.t.width;
    let loc_y = loc.t.loc_pin_y / loc.t.height;
    let desired = vsdx_place::unplace(loc.f, want, pg.height, loc_x, loc_y).map_err(|err| {
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "the box cannot be placed: {err}"
        )
    })?;
    // A cell whose value the changed components do not move (the
    // same box unplaced gives the same value) keeps what it stores,
    // whatever that is: more digits, a formula, a formula outside
    // the allow list (ruling D12).
    let unmoved = transform_unmoved(&r, Some(&h), loc.f, cur_box, pg.height, loc_x, loc_y);
    let wants = transform_wants(&r, Some(&h), &desired);
    if wants.is_empty() {
        return Ok(Default::default());
    }
    let mut cells = Vec::new();
    let mut changed_names = Vec::with_capacity(wants.len());
    // Materialise wants are held back from the first write so
    // recompute_shape can materialise them itself (with its own
    // fragment) when every dependent is evaluable; a want whose
    // formula is not evaluable is refused before anything is
    // written, and a want recompute_shape leaves stale is written
    // directly below.
    let mut held = Vec::new();
    for want in wants {
        if unmoved
            .get(&want.name)
            .is_some_and(|&base| base == want.value)
        {
            continue;
        }
        if !placeable(&[want.value]) {
            return place_refusal(&shape_addr, &field).map(|()| Default::default());
        }
        let formatted = vsd::format_inches(want.value);
        if want.present {
            if vsd::number(&want.cell.v).is_some_and(|old| vsd::format_inches(old) == formatted) {
                continue;
            }
            if (want.name == vsd::CELL_FLIP_X || want.name == vsd::CELL_FLIP_Y)
                && let Some(old) = vsd::bool(&want.cell.v)
                && vsd::format_inches(if old { 1.0 } else { 0.0 }) == formatted
            {
                continue;
            }
        }
        if want.materialise {
            if !vsdx_formula::evaluable(&want.formula) {
                return formula_refusal(
                    &shape_addr,
                    &field,
                    &[FormulaCell {
                        name: want.name,
                        formula: want.formula,
                    }],
                )
                .map(|()| Default::default());
            }
            held.push(want);
            continue;
        }
        if let Some(c) = transform_refused(&want)
            && !group_size_bound(&r, node, &want.name)
        {
            return placement_refusal(&r, node, &shape_addr, &field, &c)
                .map(|()| Default::default());
        }
        cells.push(EditCell {
            n: want.name.clone(),
            v: formatted,
            ..Default::default()
        });
        changed_names.push(want.name);
    }
    if cells.is_empty() && held.is_empty() {
        return Ok(Default::default());
    }
    // An Angle or flip equal to the one the shape inherits removes a
    // cell an earlier op of the plan made (mark_inherits).
    let style = StyleShape {
        addr: String::new(),
        part: String::new(),
        node: None,
        res: r.clone(),
        shape: Some(h.clone()),
        in_: Cell::new(units == "in"),
    };
    let cells = mark_inherits(&style, &cells);
    let stale_ends = match ws.move_shape(&shape_addr, &cells) {
        Ok(ends) => ends,
        Err(err) => return move_edit_error(&err).map(|()| Default::default()),
    };
    let mut stale_re = Vec::new();
    if !cells.is_empty() {
        stale_re = match ws.recompute_shape(&shape_addr, &changed_names) {
            Ok(stale) => stale,
            Err(err) => return move_edit_error(&err).map(|()| Default::default()),
        };
    }
    // A held LocPin that recompute_shape left stale (because
    // another dependent failed) is materialised directly with
    // its new value, whatever its unit, so the box reads back
    // as written and the LocPin is not stale.
    if !held.is_empty() {
        let stale: BTreeSet<&str> = stale_re
            .iter()
            .filter_map(|entry| entry.rsplit_once(' '))
            .map(|(_, name)| name)
            .collect();
        let fallback: Vec<EditCell> = held
            .iter()
            .filter(|want| cells.is_empty() || stale.contains(want.name.as_str()))
            .map(|want| EditCell {
                n: want.name.clone(),
                v: vsd::format_inches(want.value),
                u: want.cell.u.clone().into_owned(),
                f: "Inh".to_string(),
                ..Default::default()
            })
            .collect();
        if !fallback.is_empty() {
            if let Err(err) = ws.set_cells(&shape_addr, &fallback) {
                return move_edit_error(&err).map(|()| Default::default());
            }
            stale_re.retain(|entry| {
                let name = entry
                    .rsplit_once(' ')
                    .map_or(entry.as_str(), |(_, name)| name);
                !fallback.iter().any(|c| c.n == name)
            });
        }
    }
    let mut stale_parts = Vec::new();
    if !stale_re.is_empty() {
        stale_parts.push(stale_re.join(", ") + " left stale");
    }
    // A resized group scales its children bound to its size before
    // glued ends follow, so the ends land on the children's new
    // sites.
    // Only a write that changes the group's size scales them: a box
    // that moves the group leaves their cells (and bytes) alone.
    let mut changed = vec![shape_addr];
    if changed_names
        .iter()
        .any(|n| n == vsd::CELL_WIDTH || n == vsd::CELL_HEIGHT)
    {
        changed.extend(scale_group_children(ws, s, aliases, &changed_names)?);
    }
    let (followed, stale_follow) = follow_glue(ws, &page_addr, &stale_ends, &stale_re)?;
    changed.extend(followed);
    if !stale_follow.is_empty() {
        stale_parts.push(stale_follow);
    }
    Ok((changed, stale_parts.join("; ")))
}

/// transformUnmoved returns the value of each transform cell when
/// cur, the box the shape's stored cells give, is unplaced as it is:
/// the baseline a write compares its new values with. A cell whose new
/// value equals its baseline is not moved by the components that
/// changed, and is not written. It is empty when cur cannot be
/// unplaced, so every cell is judged by its new value alone.
pub(crate) fn transform_unmoved(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    f: vsdx_place::Frame,
    cur: geom::GeomBox,
    page_height: f64,
    loc_x: f64,
    loc_y: f64,
) -> std::collections::BTreeMap<String, f64> {
    let Ok(base) = vsdx_place::unplace(f, cur, page_height, loc_x, loc_y) else {
        return BTreeMap::new();
    };
    transform_wants(r, h, &base)
        .into_iter()
        .map(|w| (w.name, w.value))
        .collect()
}

/// transformField returns the plan field a placement failure is
/// reported at: box when a box is given, otherwise rot, flip_h or
/// flip_v, whichever is given first.
pub(crate) fn transform_field(s: &ObjectSetSpec) -> String {
    let field = if s.box_.is_some() {
        "box"
    } else if s.rot.is_some() {
        "rot"
    } else if s.flip_h.is_some() {
        "flip_h"
    } else {
        "flip_v"
    };
    field.to_string()
}

/// transformWantBox returns cur, the shape's box in view points as
/// its stored cells give it, with each component s gives that reads
/// differently from cur's in read's form replaced by the given value
/// (rot normalised to [0, 360)), or None when none was replaced. A
/// component equal to the one read shows keeps cur's unrounded value,
/// so the cells it determines are computed from the stored values
/// (ruling D12). Rot reads the same when the given number or its
/// normalisation formats as cur's (read shows 360 for a rotation just
/// under it).
pub(crate) fn transform_want_box(
    cur: geom::GeomBox,
    s: &ObjectSetSpec,
    units: &str,
) -> Option<geom::GeomBox> {
    let scale = if units == "in" {
        vsd::POINTS_PER_INCH as f64
    } else {
        1.0
    };
    let mut want = cur;
    let mut changes = false;
    for (&given, p) in
        s.box_
            .iter()
            .flatten()
            .zip([&mut want.x, &mut want.y, &mut want.w, &mut want.h])
    {
        if !shown_length(given, scale, *p) {
            *p = given * scale;
            changes = true;
        }
    }
    if let Some(rot) = s.rot {
        let shown = geom::format_num(cur.rot);
        if geom::format_num(rot) != shown && geom::format_num(geom::norm_deg(rot)) != shown {
            want.rot = geom::norm_deg(rot);
            changes = true;
        }
    }
    if let Some(flip) = s.flip_h.filter(|&flip| flip != cur.flip_h) {
        want.flip_h = flip;
        changes = true;
    }
    if let Some(flip) = s.flip_v.filter(|&flip| flip != cur.flip_v) {
        want.flip_v = flip;
        changes = true;
    }
    changes.then_some(want)
}

/// transformWant is one transform cell setTransform would write: its
/// name, its new value in stored units (inches, radians, or 0/1 for a
/// flip), and the effective cell it would replace. A materialise want
/// is a master, style or inherited dependent (a LocPin whose effective
/// formula is evaluable but not allowed): it is written as a local
/// F="Inh" cell with its unit kept, and refused when its effective
/// formula is not evaluable, instead of being left to RecomputeShape
/// whose all-or-nothing failure on another dependent would leave it
/// stale and the box wrong (CC4).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TransformWant {
    pub(crate) name: String,
    pub(crate) value: f64,
    pub(crate) cell: vsdx_sheet::SheetCell,
    pub(crate) present: bool,
    pub(crate) materialise: bool,
    pub(crate) formula: String,
}

/// transformWants returns the cells a transform write to desired
/// would write, in check order: PinX, PinY, Width, Height, Angle,
/// FlipX, FlipY, then LocPinX and LocPinY when their effective formula
/// is an allowed constant (so a constant LocPin scales with the size)
/// or, when the master (or a style) holds them as an evaluable
/// dependent, as materialise wants. A master-held LocPin whose
/// formula is not evaluable is a materialise want too, so the write
/// is refused in the formula form rather than left stale. A locally
/// held LocPin with a dependent formula is left to RecomputeShape,
/// which rewrites it keeping its formula or reports it stale.
pub(crate) fn transform_wants(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    desired: &vsdx_place::Transform,
) -> Vec<TransformWant> {
    let flip = |on: bool| if on { 1.0 } else { 0.0 };
    let mut wants = Vec::new();
    for (name, value) in [
        (vsd::CELL_PIN_X, desired.pin_x),
        (vsd::CELL_PIN_Y, desired.pin_y),
        (vsd::CELL_WIDTH, desired.width),
        (vsd::CELL_HEIGHT, desired.height),
        (vsd::CELL_ANGLE, desired.angle),
        (vsd::CELL_FLIP_X, flip(desired.flip_x)),
        (vsd::CELL_FLIP_Y, flip(desired.flip_y)),
    ] {
        let cell = r.cell(h, &shape_cell(name.to_string()));
        let present = cell.is_some();
        let (cell, _) = cell.unwrap_or_default();
        wants.push(TransformWant {
            name: name.to_string(),
            value,
            cell,
            present,
            ..Default::default()
        });
    }
    for (name, value) in [
        (vsd::CELL_LOC_PIN_X, desired.loc_pin_x),
        (vsd::CELL_LOC_PIN_Y, desired.loc_pin_y),
    ] {
        let cell = r.cell(h, &shape_cell(name.to_string()));
        let present = cell.is_some();
        let (cell, origin) = cell.unwrap_or_default();
        wants.extend(transform_loc_want(
            r, h, name, value, &cell, origin, present,
        ));
    }
    wants
}

/// transformLocWant returns the want for a LocPin cell, and whether
/// it may be written directly. An allowed effective formula (absent,
/// a constant, or Inh resolving to an allowed formula) is a plain
/// want, so a constant LocPin scales with the size. Otherwise, when
/// the cell is held by the master, a style or an Inh cell (not
/// locally), it is a materialise want carrying its effective
/// formula: the caller writes it as F="Inh" when that formula is
/// evaluable and refuses when it is not. A locally held dependent
/// LocPin is not a want: RecomputeShape rewrites it keeping its
/// formula or reports it stale.
pub(crate) fn transform_loc_want(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    name: &str,
    value: f64,
    cell: &vsdx_sheet::SheetCell,
    origin: &str,
    present: bool,
) -> Option<TransformWant> {
    if !present {
        return None;
    }
    let mut want = TransformWant {
        name: name.to_string(),
        value,
        cell: cell.clone(),
        present,
        ..Default::default()
    };
    let mut f = cell.f.clone();
    if origin == vsdx_inherit::INHERITED {
        let sheet = r
            .master_shape(h)
            .and_then(|master| master.sheet.borrow().clone());
        let Some(mc) = sheet.and_then(|sheet| sheet.cell(&shape_cell(name.to_string()))) else {
            return Some(want);
        };
        f = mc.f;
    }
    if vsdx_formula::allowed(&f) {
        return Some(want);
    }
    if origin == vsdx_inherit::LOCAL {
        return None;
    }
    want.materialise = true;
    want.formula = f.into_owned();
    Some(want)
}

/// transformRefused reports whether writing want's cell is outside
/// the allow list: its effective formula must be on the decision (c)
/// list (formula.Allowed). It returns the refused cell for the
/// formula refusal form.
pub(crate) fn transform_refused(want: &TransformWant) -> Option<FormulaCell> {
    if !want.present || vsdx_formula::allowed(&want.cell.f) {
        return None;
    }
    Some(FormulaCell {
        name: want.name.clone(),
        formula: want.cell.f.clone().into_owned(),
    })
}
