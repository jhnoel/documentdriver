use crate::*;
use gostd::{Error, Result, math, strconv, strings};
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_edit::EditCell;
use vsdx_formula::GlueKind;

// connector1d holds the CC2 helpers for Visio-authored
// connectors: the transform kernel over the closed evaluator,
// the dynamic/line family test, and the trigger and
// Geometry1 writers. It is used by set_glue.rs (object.set
// ends) and run_object_move.rs (object.move of a connector).

/// cellBegTrigger and cellEndTrigger name the begin and end
/// trigger cells of a dynamic connector.
pub(crate) const CELL_BEG_TRIGGER: &str = "BegTrigger";
/// See CELL_BEG_TRIGGER.
pub(crate) const CELL_END_TRIGGER: &str = "EndTrigger";

/// walkBeginFormula and walkEndFormula are the _WALKGLUE whole-shape
/// glue formulas of the begin and end of a dynamic connector, in
/// the corpus spellings.
pub(crate) const WALK_BEGIN_FORMULA: &str = "_WALKGLUE(BegTrigger,EndTrigger,WalkPreference)";
/// See WALK_BEGIN_FORMULA.
pub(crate) const WALK_END_FORMULA: &str = "_WALKGLUE(EndTrigger,BegTrigger,WalkPreference)";

/// The transform cells of a 1-D shape, in the dependency order of the
/// standard forms: pin, size, LocPin, angle.
const TRANSFORM_CELLS: [&str; 7] = [
    vsdx_vsd::CELL_PIN_X,
    vsdx_vsd::CELL_PIN_Y,
    vsdx_vsd::CELL_WIDTH,
    vsdx_vsd::CELL_HEIGHT,
    vsdx_vsd::CELL_LOC_PIN_X,
    vsdx_vsd::CELL_LOC_PIN_Y,
    vsdx_vsd::CELL_ANGLE,
];

/// walkFormula returns the whole-shape glue formula of one end:
/// the begin spells BegTrigger first, the end EndTrigger first.
pub(crate) fn walk_formula(begin: bool) -> String {
    if begin {
        WALK_BEGIN_FORMULA
    } else {
        WALK_END_FORMULA
    }
    .to_string()
}

/// triggerFormula returns the point/whole glue trigger formula of
/// one end: _XFTRIGGER(Sheet.Target!EventXFMod).
pub(crate) fn trigger_formula(target: u32) -> String {
    format!("_XFTRIGGER(Sheet.{target}!EventXFMod)")
}

/// dynamicMasterName is the name of Visio's master with dynamic glue.
const DYNAMIC_MASTER_NAME: &str = "Dynamic connector";

/// wholeGlueRefusal refuses whole-shape glue g, raw in the plan, on a
/// connector whose master lacks Visio's dynamic glue cells. The hint names
/// the ways out the drawing d has: a connection point of the same shape
/// (point_hint), and the Dynamic connector master when d holds it. A target
/// located lacks is refused as such.
pub(crate) fn whole_glue_refusal(
    d: &vsdx_doc::Document,
    r: &vsdx_inherit::Resolver,
    connector: &str,
    field: &str,
    raw: &str,
    (g, located, height): (&AddGlue, &Located, f64),
) -> Error {
    if let Err(err) = validate_glue_target(g, located, field) {
        return err;
    }
    let q = gostd::fmt::q;
    let named = masters_named(d, DYNAMIC_MASTER_NAME);
    let mut hint = point_hint(&located[&g.target], &g.target, field, raw, height);
    let usable = |m: &&vsdx_doc::MasterEntry| {
        !m.part.is_empty() && has_dynamic_master(r, Some(&instance_of(m.id)))
    };
    if let Some(m) = named.iter().find(usable) {
        // The name, while it means this one alone.
        let master = match named.len() {
            1 => DYNAMIC_MASTER_NAME.to_string(),
            _ => vsdx_vsd::master_id(m.id),
        };
        hint += &format!(
            ", or add the connector with object.add master {}",
            q(&master)
        );
    }
    cli::err!(cli::CODE_OPERATION_FAILED, field, "{connector} is not from a master with Visio's dynamic glue cells: whole-shape glue needs one")
        .with_hint(hint)
        .into()
}

/// effective returns the effective shape-level cell name of h and its
/// origin.
fn effective(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    name: &str,
) -> Option<(vsdx_sheet::SheetCell, vsdx_inherit::Origin)> {
    r.cell(h, &vsdx_sheet::shape_cell(name.to_string()))
}

/// master_sheet returns the sheet of h's master shape, if it has one.
fn master_sheet(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
) -> Option<Rc<vsdx_sheet::Sheet>> {
    r.master_shape(h)?.sheet.borrow().clone()
}

/// isLineTransform reports whether a connector's transform is the
/// line family: its Width formula uses SQRT or its Angle ATAN2.
/// The other family is the dynamic one (Angle constant).
pub(crate) fn is_line_transform(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
) -> bool {
    [
        (vsdx_vsd::CELL_WIDTH, "SQRT"),
        (vsdx_vsd::CELL_ANGLE, "ATAN2"),
    ]
    .into_iter()
    .any(|(cell, func)| effective(r, h, cell).is_some_and(|(c, _)| formula_has_func(&c.f, func)))
}

/// formulaHasFunc reports whether f calls the function name (a
/// Func token of that name in formula.Lex).
pub(crate) fn formula_has_func(f: &str, name: &str) -> bool {
    vsdx_formula::lex(f)
        .iter()
        .any(|tok| tok.kind == vsdx_formula::Kind::Func && ascii::equal_fold(tok.text, name))
}

/// isDynamicConnector reports whether a connector is dynamic: an
/// end's formula is _WALKGLUE, the master uses one, or the shape
/// stores ShapeRouteStyle. A dynamic free-end write sets
/// RecalcDocument and reports stale-values "<address> route".
pub(crate) fn is_dynamic_connector(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
) -> bool {
    let ends = [
        vsdx_vsd::CELL_BEGIN_X,
        vsdx_vsd::CELL_BEGIN_Y,
        vsdx_vsd::CELL_END_X,
        vsdx_vsd::CELL_END_Y,
    ];
    if ends.into_iter().any(|name| {
        effective(r, h, name).is_some_and(|(c, _)| {
            vsdx_formula::glue_form(&c.f).is_some_and(|g| g.kind == GlueKind::GlueWhole)
        })
    }) {
        return true;
    }
    if effective(r, h, "ShapeRouteStyle").is_some() {
        return true;
    }
    master_sheet(r, h)
        .and_then(|s| s.cell(&vsdx_sheet::shape_cell(vsdx_vsd::CELL_WIDTH)))
        .is_some_and(|c| is_dynamic_width_formula(&c.f))
}

/// isDynamicWidthFormula reports whether a Width formula is the
/// dynamic GUARD(EndX-BeginX) (spaces and case ignored).
pub(crate) fn is_dynamic_width_formula(f: &str) -> bool {
    strings::equal_fold(&f.replace(' ', ""), "GUARD(EndX-BeginX)")
}

/// hasDynamicMaster reports whether the connector's master is a
/// dynamic connector master: it stores BegTrigger/EndTrigger with
/// _XFTRIGGER(EventXFMod), or its Width is GUARD(EndX-BeginX). It
/// is false for a master-less connector and for a 2-D master.
pub(crate) fn has_dynamic_master(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
) -> bool {
    let Some(sheet) = master_sheet(r, h) else {
        return false;
    };
    let stored = |name: &str| sheet.cell(&vsdx_sheet::shape_cell(name.to_string()));
    let triggers = [CELL_BEG_TRIGGER, CELL_END_TRIGGER]
        .into_iter()
        .any(|name| {
            stored(name)
                .and_then(|c| vsdx_formula::glue_form(&c.f))
                .is_some_and(|g| g.kind == GlueKind::GlueTrigger && g.sheet == 0)
        });
    triggers
        || (stored(vsdx_vsd::CELL_WIDTH).is_some_and(|c| is_dynamic_width_formula(&c.f))
            && stored(vsdx_vsd::CELL_BEGIN_X).is_some())
}

/// evalTransform re-evaluates every transform cell whose effective
/// formula is CC1-evaluable and returns the new transform for new
/// ends. A constant, Inh, or absent cell keeps its current value.
/// A cell outside those forms is operation_failed at field, in the
/// formula refusal form. It allocates in proportion to the
/// formula texts only.
#[allow(clippy::too_many_arguments)]
pub(crate) fn eval_transform(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    shape_addr: &str,
    field: &str,
    begin_x: f64,
    begin_y: f64,
    end_x: f64,
    end_y: f64,
) -> Result<EndOfConnector> {
    let mut wants = Vec::with_capacity(TRANSFORM_CELLS.len());
    let mut vals: BTreeMap<String, f64> = [
        ("beginx", begin_x),
        ("beginy", begin_y),
        ("endx", end_x),
        ("endy", end_y),
    ]
    .map(|(n, v)| (n.to_string(), v))
    .into();
    for name in TRANSFORM_CELLS {
        let Some((cell, origin)) = effective(r, h, name) else {
            continue;
        };
        let Some(v) = vsdx_vsd::number(&cell.v) else {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} {name} is not a number"
            )
            .into());
        };
        let mut f = cell.f;
        // An Inherited cell (F="Inh") takes its master's
        // formula; without a master it keeps its cached
        // value.
        if origin == vsdx_inherit::INHERITED
            && f == vsdx_vsd::FORMULA_INHERITED
            && let Some(mc) =
                master_sheet(r, h).and_then(|s| s.cell(&vsdx_sheet::shape_cell(name.to_string())))
            && mc.has_f
            && !mc.f.is_empty()
        {
            f = mc.f;
        }
        wants.push((name, f, cell.has_f));
        // The cell's own current value is the fallback for a
        // reference to a transform cell not yet computed: the
        // order below (pin, size, locpin, angle) is the
        // dependency order of the standard forms, so a
        // reference to an earlier cell reads its new value.
        vals.insert(ascii::lower(name), v);
    }
    for (name, f, has_f) in wants {
        // A constant, THEMEVAL, an Inh with no master formula or a
        // No Formula spelling: the cached value is the value, F kept.
        if !has_f
            || f.is_empty()
            || f == vsdx_vsd::FORMULA_INHERITED
            || f == vsdx_vsd::FORMULA_NONE
            || vsdx_formula::allowed(&f)
        {
            continue;
        }
        // New ends win, then computed transform cells, then current
        // effective values.
        let cell = |r: &str| vals.get(&ascii::lower(r)).copied();
        let evaluated = if vsdx_formula::evaluable(&f) {
            vsdx_formula::eval(&f, Some(&cell)).ok()
        } else {
            None
        };
        let Some(v) = evaluated else {
            formula_refusal(
                shape_addr,
                field,
                &[FormulaCell {
                    name: name.to_string(),
                    formula: f.into_owned(),
                }],
            )?;
            continue;
        };
        if !v.is_finite() {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} cannot be placed"
            )
            .into());
        }
        vals.insert(ascii::lower(name), v);
    }
    // Absent cells (no effective cell) keep the transform's
    // zero; SetConnectorEnds leaves absent cells alone.
    let [pin_x, pin_y, width, height, loc_pin_x, loc_pin_y, angle] =
        TRANSFORM_CELLS.map(|n| vals.get(&ascii::lower(n)).copied().unwrap_or(0.0));
    Ok(EndOfConnector {
        pin_x,
        pin_y,
        width,
        height,
        loc_pin_x,
        loc_pin_y,
        angle,
        present: true,
    })
}

/// endOfConnector is one evaluated transform: the new PinX/PinY,
/// Width, Height, LocPinX/Y and Angle for new ends.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct EndOfConnector {
    pub(crate) pin_x: f64,
    pub(crate) pin_y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) loc_pin_x: f64,
    pub(crate) loc_pin_y: f64,
    pub(crate) angle: f64,
    pub(crate) present: bool,
}

impl EndOfConnector {
    /// connector_ends is the edit layer's desired state for begin and end
    /// with this transform.
    pub(crate) fn connector_ends(
        self,
        begin: vsdx_edit::GlueEnd,
        end: vsdx_edit::GlueEnd,
    ) -> vsdx_edit::ConnectorEnds {
        vsdx_edit::ConnectorEnds {
            begin,
            end,
            pin_x: self.pin_x,
            pin_y: self.pin_y,
            width: self.width,
            height: self.height,
            loc_pin_x: self.loc_pin_x,
            loc_pin_y: self.loc_pin_y,
            angle: self.angle,
        }
    }
}

/// checkConnectorEditable refuses a connector whose transform or
/// end cells are outside CC1's editability test: every transform
/// cell is a constant, Inh, or evaluable, and every end cell is a
/// constant or a glue form. An Inh transform cell passes. The
/// refusal is at field, in the formula refusal form.
pub(crate) fn check_connector_editable(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    shape_addr: &str,
    field: &str,
) -> Result<()> {
    for name in TRANSFORM_CELLS {
        let Some((cell, origin)) = effective(r, h, name) else {
            continue;
        };
        let f = cell.f;
        if origin == vsdx_inherit::INHERITED
            || !cell.has_f
            || f.is_empty()
            || vsdx_formula::allowed(&f)
        {
            continue;
        }
        if f == vsdx_vsd::FORMULA_INHERITED || f == vsdx_vsd::FORMULA_NONE {
            continue;
        }
        if !vsdx_formula::evaluable(&f) {
            return formula_refusal(
                shape_addr,
                field,
                &[FormulaCell {
                    name: name.to_string(),
                    formula: f.into_owned(),
                }],
            );
        }
    }
    Ok(())
}

/// connects_of returns the Connect rows of the page's (last) Connects
/// element whose FromSheet is id, each with its FromCell.
fn connects_of(root: Node, id: u32) -> impl Iterator<Item = (Node, String)> {
    root.elements_seq()
        .filter(|c| c.local() == vsdx_vsd::ELEM_CONNECTS && vsdx_vsd::is_main(c.space()))
        .last()
        .into_iter()
        .flat_map(|connects| connects.elements_seq())
        .filter(move |c| {
            c.local() == vsdx_vsd::ELEM_CONNECT && connect_id_of(*c, "FromSheet") == Some(id)
        })
        .map(|c| (c, attr_of(c, "FromCell")))
}

/// currentGlue returns the glue of one end from the page's Connect rows:
/// the target sheet, the point (0 for whole-shape glue), whole, and
/// present (a Connect row of that end exists). A Connect to any
/// other cell is present but neither point nor whole.
pub(crate) fn current_glue(root: Node, id: u32, begin: bool) -> (u32, i64, bool, bool) {
    let from_cell = if begin {
        vsdx_vsd::FROM_CELL_BEGIN
    } else {
        vsdx_vsd::FROM_CELL_END
    };
    let Some((c, _)) = connects_of(root, id).find(|(_, cell)| cell == from_cell) else {
        return (0, 0, false, false);
    };
    // Go's ParseUint gives the largest value for a number out of range.
    let to_id = connect_id_of(c, "ToSheet").unwrap_or_else(|| {
        let raw = attr_of(c, "ToSheet");
        if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) {
            u32::MAX
        } else {
            0
        }
    });
    let to_cell = attr_of(c, "ToCell");
    if to_cell == vsdx_vsd::TO_CELL_PIN {
        return (to_id, 0, true, true);
    }
    let point = to_cell
        .strip_prefix(vsdx_vsd::TO_CELL_CONNECTION_PFX)
        .and_then(|after| strconv::atoi(after).ok());
    (to_id, point.unwrap_or(0), false, true)
}

/// isGluedEnd reports whether one end of the connector at node is
/// glued: a Connect row of that end, or a glue formula on the
/// end's cells. It walks the page Connects once for both ends.
pub(crate) fn is_glued_ends(
    root: Node,
    id: u32,
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
) -> (bool, bool) {
    let (mut begin, mut end) = (false, false);
    for (_, cell) in connects_of(root, id) {
        begin |= cell == vsdx_vsd::FROM_CELL_BEGIN;
        end |= cell == vsdx_vsd::FROM_CELL_END;
    }
    let by_formula = |names: [&str; 2]| {
        names
            .into_iter()
            .any(|name| effective(r, h, name).is_some_and(|(c, _)| is_glue_formula_f(&c.f)))
    };
    (
        begin || by_formula([vsdx_vsd::CELL_BEGIN_X, vsdx_vsd::CELL_BEGIN_Y]),
        end || by_formula([vsdx_vsd::CELL_END_X, vsdx_vsd::CELL_END_Y]),
    )
}

/// isGlueFormulaF reports whether f is a glue formula: PAR(PNT)
/// or _WALKGLUE, per formula.GlueForm.
pub(crate) fn is_glue_formula_f(f: &str) -> bool {
    !f.is_empty()
        && vsdx_formula::glue_form(f)
            .is_some_and(|g| matches!(g.kind, GlueKind::GluePoint | GlueKind::GlueWhole))
}

/// wholeEdgeView returns the cached whole-glue end as a view
/// point: the midpoint of the edge of the target at loc whose
/// outward normal is closest to the direction of other (all in
/// view points, y down). The target's local edge midpoints are
/// its (0, H/2), (W, H/2), (W/2, 0) and (W/2, H); the centre is
/// (LocPinX, LocPinY).
pub(crate) fn whole_edge_view(loc: &AddLocated, other: geom::Pt, height: f64) -> geom::Pt {
    let t = &loc.t;
    let site = |x: f64, y: f64| vsdx_place::site(loc.f, t, x, y, height);
    let centre = site(t.loc_pin_x, t.loc_pin_y);
    if !(t.width > 0.0 && t.height > 0.0) {
        // A degenerate box: its pin view point.
        return centre;
    }
    let mut dx = other.x - centre.x;
    let dy = other.y - centre.y;
    if dx == 0.0 && dy == 0.0 {
        dx = 1.0;
    }
    let mid = [
        site(0.0, t.height * 0.5),
        site(t.width, t.height * 0.5),
        site(t.width * 0.5, 0.0),
        site(t.width * 0.5, t.height),
    ];
    let mut best = mid[0];
    let mut best_dot = f64::NEG_INFINITY;
    for p in mid {
        let nx = p.x - centre.x;
        let ny = p.y - centre.y;
        // Outward normal of the edge through p: p is on the
        // edge, so the normal is p-centre (the edge midpoint
        // minus centre), compared by direction only.
        let norm = math::hypot(nx, ny);
        if norm == 0.0 {
            continue;
        }
        let dot = (nx * dx + ny * dy) / norm;
        if dot > best_dot {
            best_dot = dot;
            best = p;
        }
    }
    best
}

/// findShapeCell returns the direct Cell child of node with N
/// name, or nil.
pub(crate) fn find_shape_cell(node: Node, name: &str) -> Option<Node> {
    node.elements_seq().find(|c| {
        c.local() == vsdx_vsd::ELEM_CELL && vsdx_vsd::is_main(c.space()) && attr_of(*c, "N") == name
    })
}

/// connectIDOf parses a Connect row's id attribute as a uint32.
pub(crate) fn connect_id_of(c: Node, name: &str) -> Option<u32> {
    strconv::parse_uint(&attr_of(c, name), 10, 32)
        .ok()
        .map(|u| u as u32)
}

/// connectorPagePart returns the part of the page a names, using the
/// document of ws, for core writes on its shapes.
pub(crate) fn connector_page_part(
    _ws: &vsdx_edit::Workspace,
    d: &vsdx_doc::Document,
    a: &vsdx_vsd::Address,
) -> Result<String> {
    let page = vsdx_vsd::page_id(a.container, a.page_dup);
    let nth = usize::try_from(a.page_dup.saturating_sub(1)).unwrap_or(usize::MAX);
    let part = d
        .pages
        .borrow()
        .iter()
        .filter(|p| p.id == a.container)
        .nth(nth)
        .map(|p| p.part.clone());
    match part {
        Some(part) if part.is_empty() => Err(cli::err!(
            cli::CODE_UNREADABLE_TARGET,
            "at",
            "{page} cannot be edited safely"
        )
        .into()),
        Some(part) => Ok(part),
        None => Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no page {page}: not found").into()),
    }
}

/// writeTriggerGlue writes the trigger cell of one glued end:
/// V 2 and _XFTRIGGER(Sheet.Target!EventXFMod), through SetCells
/// (which creates the cell when the shape stores none), when the
/// effective trigger differs. It reports whether it changed
/// anything.
pub(crate) fn write_trigger_glue(
    ws: &vsdx_edit::Workspace,
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    shape_addr: &str,
    trigger: &str,
    target: u32,
) -> Result<bool> {
    let want = trigger_formula(target);
    if effective(r, h, trigger).is_some_and(|(cell, _)| cell.v == "2" && cell.f == want) {
        return Ok(false);
    }
    ws.set_cells(
        shape_addr,
        &[EditCell {
            n: trigger.to_string(),
            v: "2".to_string(),
            f: want,
            ..Default::default()
        }],
    )?;
    Ok(true)
}

/// freeTrigger frees the trigger cell of one end freed by "none":
/// when the connector is from a master with Visio's dynamic glue
/// cells the local cell is removed (the shape inherits the
/// master's _XFTRIGGER(EventXFMod)), else the local cell keeps
/// its V with its F removed. It reports whether it changed
/// anything. part is the shape's page part, for the core deletion.
pub(crate) fn free_trigger(
    ws: &vsdx_edit::Workspace,
    part: &str,
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    shape_addr: &str,
    trigger: &str,
    node: Node,
) -> Result<bool> {
    let Some(local) = find_shape_cell(node, trigger) else {
        return Ok(false);
    };
    if has_dynamic_master(r, h) {
        ws.core()
            .target(part, shape_addr, &[node])
            .remove_node(local)?;
        return Ok(true);
    }
    if attr_of(local, "F").is_empty() {
        return Ok(false);
    }
    ws.set_cells(
        shape_addr,
        &[EditCell {
            n: trigger.to_string(),
            v: attr_of(local, "V"),
            ..Default::default()
        }],
    )?;
    Ok(true)
}

/// writeGeometry1 rewrites the stored Geometry1 (MoveTo IX 1,
/// LineTo IX 2) of node as the straight two-point line for one
/// evaluated transform: in the line family both points are at
/// Height/2, in the dynamic family at LocPinY+(BeginY-PinY) and
/// LocPinY+(EndY-PinY) (MoveTo(0, yb), LineTo(Width, ye)). Each
/// of the four cells is written only when the shape stores it
/// and its V differs. It reports whether it changed anything.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_geometry1(
    ws: &vsdx_edit::Workspace,
    part: &str,
    shape_addr: &str,
    node: Node,
    line: bool,
    tr: EndOfConnector,
    begin_y: f64,
    end_y: f64,
) -> Result<bool> {
    let section = node.elements_seq().find(|c| {
        c.local() == vsdx_vsd::ELEM_SECTION
            && vsdx_vsd::is_main(c.space())
            && attr_of(*c, "N") == vsdx_vsd::SECTION_GEOMETRY
            && matches!(attr_of(*c, "IX").as_str(), "0" | "")
    });
    let Some(section) = section else {
        return Ok(false);
    };
    let row = |typ: &str| {
        section
            .elements_seq()
            .find(|row| row.local() == vsdx_vsd::ELEM_ROW && attr_of(*row, "T") == typ)
    };
    let (move_to, line_to) = (row("MoveTo"), row("LineTo"));
    let (yb, ye) = geometry1_y(line, tr, begin_y, end_y);
    let handle = ws.core().target(part, shape_addr, &[node]);
    let mut changed = false;
    for (row, name, value) in [
        (move_to, "X", 0.0),
        (move_to, "Y", yb),
        (line_to, "X", tr.width),
        (line_to, "Y", ye),
    ] {
        let Some(c) = row.and_then(|row| cell_of(row, name)) else {
            continue;
        };
        let want = vsdx_vsd::format_inches(value);
        if vsdx_vsd::number(&attr_of(c, "V"))
            .is_some_and(|old| vsdx_vsd::format_inches(old) == want)
        {
            continue;
        }
        handle.set_node_attr(c, "V", &want)?;
        changed = true;
    }
    Ok(changed)
}

/// geometry1Y returns the local Y of the MoveTo and LineTo of the
/// straight Geometry1 writeGeometry1 writes for one evaluated
/// transform: Height/2 for both in the line family, and
/// LocPinY+(BeginY-PinY), LocPinY+(EndY-PinY) in the dynamic family.
pub(crate) fn geometry1_y(line: bool, tr: EndOfConnector, begin_y: f64, end_y: f64) -> (f64, f64) {
    if line {
        return (tr.height * 0.5, tr.height * 0.5);
    }
    (
        tr.loc_pin_y + (begin_y - tr.pin_y),
        tr.loc_pin_y + (end_y - tr.pin_y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_formulas() {
        assert_eq!(
            walk_formula(true),
            "_WALKGLUE(BegTrigger,EndTrigger,WalkPreference)"
        );
        assert_eq!(
            walk_formula(false),
            "_WALKGLUE(EndTrigger,BegTrigger,WalkPreference)"
        );
        assert_eq!(trigger_formula(7), "_XFTRIGGER(Sheet.7!EventXFMod)");
        assert!(is_dynamic_width_formula("guard( endx - beginx )"));
        assert!(formula_has_func("sqrt((EndX-BeginX)^2)", "SQRT"));
        assert!(!formula_has_func("Width*0.5", "SQRT"));
        assert!(is_glue_formula_f(
            "PAR(PNT(Sheet.2!Connections.X1,Sheet.2!Connections.Y1))"
        ));
        assert!(is_glue_formula_f(WALK_END_FORMULA));
        assert!(!is_glue_formula_f("_XFTRIGGER(EventXFMod)"));
    }

    #[test]
    fn picks_the_edge_facing_the_other_end() {
        let t = vsdx_place::Transform {
            pin_x: 2.0,
            pin_y: 2.0,
            width: 2.0,
            height: 1.0,
            loc_pin_x: 1.0,
            loc_pin_y: 0.5,
            ..Default::default()
        };
        let loc = AddLocated {
            t,
            f: vsdx_place::page(),
            ok: true,
            ..Default::default()
        };
        let at = |x: f64, y: f64| {
            let p = whole_edge_view(&loc, geom::Pt { x, y }, 11.0);
            (p.x.round(), p.y.round())
        };
        assert_eq!(at(1000.0, 648.0), (216.0, 648.0));
        assert_eq!(at(-1000.0, 648.0), (72.0, 648.0));
        assert_eq!(at(144.0, 0.0), (144.0, 612.0));
        assert_eq!(at(144.0, 648.0), (216.0, 648.0));
    }

    #[test]
    fn places_the_line() {
        let tr = EndOfConnector {
            height: 2.0,
            pin_y: 3.0,
            loc_pin_y: 1.0,
            ..Default::default()
        };
        assert_eq!(geometry1_y(true, tr, 5.0, 6.0), (1.0, 1.0));
        assert_eq!(geometry1_y(false, tr, 5.0, 6.0), (3.0, 4.0));
    }
}
