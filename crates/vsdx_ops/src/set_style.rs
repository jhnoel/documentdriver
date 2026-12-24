use crate::*;
use ooxml_tree::Node;
use std::cell::Cell;
use std::rc::Rc;

/// styleShape is what setStyle reads of its target before writing: the
/// shape's address in the page, the page part that holds it, its node in
/// the working tree, and its resolver shape for effective cells.
#[derive(Clone)]
pub(crate) struct StyleShape {
    pub(crate) addr: String,
    pub(crate) part: String,
    pub(crate) node: Option<Node>,
    pub(crate) res: Rc<vsdx_inherit::Resolver>,
    pub(crate) shape: Option<Rc<vsdx_inherit::Shape>>,
    /// in is whether the plan's units are inches: lengths compare in
    /// read's form in those units (markInherits, as shownLength).
    pub(crate) in_: Cell<bool>,
}

/// setStyle applies the style fields of s (fill, line and name) to the
/// shape at s.At, which it resolves through aliases, and returns the
/// changed address when it wrote anything. Fill "none" writes
/// FillPattern 0 and removes the FillForegnd, FillBkgnd and
/// FillBkgndTrans an earlier op of the plan made, a hex writes
/// FillForegnd with FillPattern 1 and a pattern fill its cells
/// (fillCells); line "none" writes LinePattern 0 and removes the
/// LineColor and LineWeight an earlier op of the plan made, and a line
/// writes LineWeight in inches
/// for w (in the plan's units), LineColor for color and LinePattern for
/// dash, adding LinePattern 1 when a weight or colour would otherwise
/// stay hidden under a none line; name writes Name and NameU. A cell
/// whose effective formula is outside formula.Allowed is refused with
/// operation_failed at at, naming the cell and formula, before anything
/// is written, and a field whose effective value already equals the
/// wanted one writes nothing. Foreign, guide, master and stencil
/// shapes are operation_failed at at, a missing shape is not_found at
/// at, and an unreadable page part is unreadable_target.
pub(crate) fn set_style(
    ws: &vsdx_edit::Workspace,
    s: &ObjectSetSpec,
    aliases: &std::collections::BTreeMap<String, String>,
    units: &str,
) -> std::result::Result<(Vec<String>, String), gostd::Error> {
    if s.fill.is_none() && s.line.is_none() && s.name.is_none() && s.shadow.is_none() {
        return Ok(Default::default());
    }
    let addr = resolve_shape(&s.at, aliases)?;
    let scale = if units == "in" {
        vsdx_vsd::POINTS_PER_INCH as f64
    } else {
        1.0
    };
    let hex = style_fill_hex_spec(s)?;
    let color = style_line_spec(s)?;
    let Ok(a) = vsdx_vsd::parse(&addr) else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{addr} is not a shape address"
        )
        .into());
    };
    let st = load_style_shape(ws, &a, &addr)?;
    st.in_.set(units == "in");
    shape_refusal(&st.res, st.shape.as_deref(), &addr, "at", false)?;
    let mut cells = style_cells(&st, s, &hex, &color, scale)?;
    cells.extend(line_end_cells(&st, s)?);
    cells.extend(shadow_cells(&st, s, scale)?);
    let new_name = s
        .name
        .as_deref()
        .filter(|name| st.node.and_then(|n| n.attr("Name")).unwrap_or_default() != *name);
    if cells.is_empty() && new_name.is_none() {
        return Ok(Default::default());
    }
    if !cells.is_empty() {
        ws.set_cells(&addr, &cells)?;
    }
    if let Some(name) = new_name {
        style_set_name(ws, &st, name)?;
    }
    Ok((vec![addr], String::new()))
}

/// styleFillHexSpec validates and normalises the fill of s: "" when
/// s has no fill or fill none, otherwise the upper-case hex, with an
/// operation_failed fault at fill for a colour that is not #RRGGBB.
pub(crate) fn style_fill_hex_spec(s: &ObjectSetSpec) -> std::result::Result<String, gostd::Error> {
    let Some(fill) = s.fill.as_ref().filter(|f| !f.none) else {
        return Ok(String::new());
    };
    vsdx_vsd::color(&fill.hex).ok_or_else(|| {
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            "fill",
            "hex {} is not #RRGGBB",
            gostd::fmt::q(&fill.hex)
        )
        .into()
    })
}

/// styleLineSpec validates and normalises the line of s and returns its
/// colour in upper case, or "" when it has none: an operation_failed
/// fault at line for a weight that is not finite or is negative, or a
/// colour that is not #RRGGBB.
pub(crate) fn style_line_spec(s: &ObjectSetSpec) -> std::result::Result<String, gostd::Error> {
    let Some(line) = s.line.as_ref().filter(|l| !l.none) else {
        return Ok(String::new());
    };
    if let Some(w) = line.width
        && (!w.is_finite() || w < 0.0)
    {
        let w = gostd::fmt::v_f64(w);
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "line",
            "width {w} is not a finite non-negative number"
        )
        .into());
    }
    if line.color.is_empty() {
        return Ok(String::new());
    }
    vsdx_vsd::color(&line.color).ok_or_else(|| {
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            "line",
            "color {} is not #RRGGBB",
            gostd::fmt::q(&line.color)
        )
        .into()
    })
}

/// loadStyleShape reads the target shape a of address addr from the
/// working tree of its page, found through the workspace's document
/// (ws.Doc, so a page an earlier op added is found): the shape node from
/// the core's tree (so a prior op's writes are visible), its page part, and its resolver
/// shape, refusing stencils, Foreign and guide shapes, and reporting a
/// missing page or shape as not_found at at and an unreadable page part
/// as unreadable_target.
pub(crate) fn load_style_shape(
    ws: &vsdx_edit::Workspace,
    a: &vsdx_vsd::Address,
    addr: &str,
) -> std::result::Result<Rc<StyleShape>, gostd::Error> {
    let st = load_shape_sheet(ws, a, addr)?;
    if let Some(typ) = st.node.and_then(foreign_or_guide) {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{addr} is a {typ} shape: style cannot be set"
        )
        .into());
    }
    Ok(st)
}

/// loadShapeSheet reads the shape a of address addr as loadStyleShape
/// does, Foreign and guide shapes included (their place cells are
/// written by object.group).
pub(crate) fn load_shape_sheet(
    ws: &vsdx_edit::Workspace,
    a: &vsdx_vsd::Address,
    addr: &str,
) -> std::result::Result<Rc<StyleShape>, gostd::Error> {
    let d = ws.doc();
    if d.kind.get() == vsdx_doc::STENCIL {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{addr} is in a stencil: stencils cannot be edited"
        )
        .into());
    }
    let (part, root) = page_contents(ws, a)?;
    let Some(node) = ws.shape_in(&part, root, a.shape, a.dup) else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no {addr}: not found").into());
    };
    let shape = text_shape_of(node);
    let (entry, _, ok) = find_page_entry(&d, a);
    if ok && entry.page_sheet.is_some() {
        *shape.page.borrow_mut() = Some(vsdx_inherit::page_shape(entry.page_sheet));
    }
    Ok(Rc::new(StyleShape {
        addr: addr.to_string(),
        part,
        node: Some(node),
        res: vsdx_inherit::new(&d),
        shape: Some(shape),
        in_: Cell::new(false),
    }))
}

/// pageContents returns the part and the working PageContents root of
/// the page of address a (its Container and PageDup), found through the
/// workspace's document (ws.Doc, so a page an earlier op added is
/// found), refusing a stencil (operation_failed at at), and reporting a
/// missing page as not_found at at and an unreadable page part as
/// unreadable_target.
pub(crate) fn page_contents(
    ws: &vsdx_edit::Workspace,
    a: &vsdx_vsd::Address,
) -> std::result::Result<(String, Node), gostd::Error> {
    // The workspace's document has the pages earlier operations added; a
    // document opened from the package does not.
    let d = ws.doc();
    let page = vsdx_vsd::page_id(a.container, a.page_dup);
    if d.kind.get() == vsdx_doc::STENCIL {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{page} is in a stencil: stencils cannot be edited"
        )
        .into());
    }
    let (entry, depth, found) = find_page_entry(&d, a);
    if !found {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no {page}: not found").into());
    }
    let unreadable = |detail: String| {
        gostd::Error::of(vsdx_edit::Unreadable {
            target: vsdx_vsd::page_id(entry.id, depth),
            detail,
        })
    };
    if entry.part.is_empty() {
        return Err(unreadable("it has no part".to_string()));
    }
    let working = ws
        .core()
        .tree(&entry.part)
        .map_err(|e| unreadable(vsdx_doc::why(&e)))?;
    match working.root() {
        Some(root)
            if vsdx_vsd::is_main(root.space()) && root.local() == vsdx_vsd::ELEM_PAGE_CONTENTS =>
        {
            Ok((entry.part.clone(), root))
        }
        _ => Err(unreadable(format!(
            "it is not a {} part",
            vsdx_vsd::ELEM_PAGE_CONTENTS
        ))),
    }
}

/// findPageEntry returns the page entry of address a in d (its
/// Container, the a.PageDup-th page of that ID) and its duplicate
/// depth, and false when d has no such page.
pub(crate) fn find_page_entry(
    d: &vsdx_doc::Document,
    a: &vsdx_vsd::Address,
) -> (vsdx_doc::PageEntry, i64, bool) {
    let mut depth = 0;
    for p in d.pages.borrow().iter().filter(|p| p.id == a.container) {
        depth += 1;
        if depth == a.page_dup {
            return (p.clone(), depth, true);
        }
    }
    (vsdx_doc::PageEntry::default(), depth, false)
}

/// styleCells builds the cells setStyle writes for the fill and line
/// of s on st, in Visio order, skipping a field whose effective value
/// already equals the wanted one and marking each field's cells
/// through markInherits (a solid fill also removes the background
/// cells an earlier op of the plan made), and reports an
/// operation_failed fault when a cell to be written is outside
/// formula.Allowed, in the formula refusal form at fill or line.
pub(crate) fn style_cells(
    st: &StyleShape,
    s: &ObjectSetSpec,
    hex: &str,
    color: &str,
    scale: f64,
) -> std::result::Result<Vec<vsdx_edit::EditCell>, gostd::Error> {
    let mut cells = Vec::new();
    match &s.fill {
        Some(fill) if fill.none => {
            if !style_pattern_is(st, vsdx_vsd::CELL_FILL_PATTERN, 0.0) {
                allow_write(st, vsdx_vsd::CELL_FILL_PATTERN, "fill")?;
                cells.extend(mark_inherits(
                    st,
                    &[value_cell(vsdx_vsd::CELL_FILL_PATTERN, "0")],
                ));
                // "none" shows no colour or background: those an earlier
                // op of the plan made go, so a later op that shows the
                // fill again starts from the input's (ruling D7).
                cells.extend(drop_cells(&[
                    vsdx_vsd::CELL_FILL_FOREGND,
                    vsdx_vsd::CELL_FILL_BKGND,
                    vsdx_vsd::CELL_FILL_BKGND_TRANS,
                ]));
            }
        }
        Some(spec) if !style_fill_matches(st, spec, hex) => {
            let fill = fill_cells(spec, hex);
            for c in &fill {
                allow_write(st, &c.n, "fill")?;
            }
            cells.extend(mark_inherits(st, &fill));
            if spec.pattern.is_empty() {
                // A solid fill shows no background: one an earlier op of
                // the plan made goes.
                cells.extend(drop_cells(&[
                    vsdx_vsd::CELL_FILL_BKGND,
                    vsdx_vsd::CELL_FILL_BKGND_TRANS,
                ]));
            } else if spec.bg_none {
                cells.extend(drop_cells(&[vsdx_vsd::CELL_FILL_BKGND]));
            }
        }
        _ => {}
    }
    let Some(line) = &s.line else {
        return Ok(cells);
    };
    if line.none {
        if !style_pattern_is(st, vsdx_vsd::CELL_LINE_PATTERN, 0.0) {
            allow_write(st, vsdx_vsd::CELL_LINE_PATTERN, "line")?;
            cells.extend(mark_inherits(
                st,
                &[value_cell(vsdx_vsd::CELL_LINE_PATTERN, "0")],
            ));
            // As for fill: the colour and weight an earlier op of the plan
            // made go (ruling D7).
            cells.extend(drop_cells(&[
                vsdx_vsd::CELL_LINE_COLOR,
                vsdx_vsd::CELL_LINE_WEIGHT,
            ]));
        }
        return Ok(cells);
    }
    cells.extend(mark_inherits(
        st,
        &style_line_cells(st, line, color, scale)?,
    ));
    Ok(cells)
}

/// allowWrite is the formula refusal at field when the effective cell
/// name of st may not be written (styleRefused).
pub(crate) fn allow_write(
    st: &StyleShape,
    name: &str,
    field: &str,
) -> std::result::Result<(), gostd::Error> {
    if let Some(c) = style_refused(st, name) {
        formula_refusal(&st.addr, field, &[c])?;
    }
    Ok(())
}

/// valueCell is the cell n holding the value v.
pub(crate) fn value_cell(n: &str, v: impl Into<String>) -> vsdx_edit::EditCell {
    vsdx_edit::EditCell {
        n: n.to_string(),
        v: v.into(),
        ..Default::default()
    }
}

/// styleLineCells builds the cells for the non-none line: the present
/// w, color and dash, with LinePattern 1 when a
/// weight or colour would stay hidden under a none pattern or a themed
/// one whose theme value is not derived.
pub(crate) fn style_line_cells(
    st: &StyleShape,
    line: &LineSpec,
    color: &str,
    scale: f64,
) -> std::result::Result<Vec<vsdx_edit::EditCell>, gostd::Error> {
    let mut cells = Vec::new();
    if line.width.is_none() && color.is_empty() && line.dash.is_empty() {
        return Ok(cells);
    }
    let hidden = style_pattern_is(st, vsdx_vsd::CELL_LINE_PATTERN, 0.0)
        || style_pattern_themed(st, vsdx_vsd::CELL_LINE_PATTERN);
    if !hidden && style_line_matches(st, line, color, scale) {
        return Ok(cells);
    }
    if !color.is_empty() {
        allow_write(st, vsdx_vsd::CELL_LINE_COLOR, "line")?;
        cells.push(value_cell(vsdx_vsd::CELL_LINE_COLOR, color));
    }
    if let Some(w) = line.width {
        allow_write(st, vsdx_vsd::CELL_LINE_WEIGHT, "line")?;
        cells.push(value_cell(
            vsdx_vsd::CELL_LINE_WEIGHT,
            vsdx_vsd::format_inches(w * scale / vsdx_vsd::POINTS_PER_INCH as f64),
        ));
    }
    if !line.dash.is_empty() {
        allow_write(st, vsdx_vsd::CELL_LINE_PATTERN, "line")?;
        cells.push(value_cell(vsdx_vsd::CELL_LINE_PATTERN, &line.dash));
    } else if hidden && (line.width.is_some() || !color.is_empty()) {
        allow_write(st, vsdx_vsd::CELL_LINE_PATTERN, "line")?;
        cells.push(value_cell(vsdx_vsd::CELL_LINE_PATTERN, "1"));
    }
    Ok(cells)
}

/// styleLineMatches reports whether every present field of the line
/// already equals the effective line of st.
pub(crate) fn style_line_matches(
    st: &StyleShape,
    line: &LineSpec,
    color: &str,
    scale: f64,
) -> bool {
    let shown = |w: f64| {
        let got = style_number_cell(st, vsdx_vsd::CELL_LINE_WEIGHT);
        got.is_some_and(|got| shown_length(w, scale, got * vsdx_vsd::POINTS_PER_INCH as f64))
    };
    line.width.is_none_or(shown)
        && (color.is_empty()
            || style_color_cell(st, vsdx_vsd::CELL_LINE_COLOR).as_deref() == Some(color))
        && (line.dash.is_empty()
            || style_stored_cell(st, vsdx_vsd::CELL_LINE_PATTERN).as_ref() == Some(&line.dash))
}

/// stylePatternIs reports whether the effective cell name of st is the
/// number want (a stored 0 for a none fill or line).
pub(crate) fn style_pattern_is(st: &StyleShape, name: &str, want: f64) -> bool {
    style_number_cell(st, name) == Some(want)
}

/// stylePatternThemed reports whether the effective cell name of st
/// stores the themed value and its theme value is not derived
/// (inherit.Resolver.Effective).
pub(crate) fn style_pattern_themed(st: &StyleShape, name: &str) -> bool {
    style_stored_cell(st, name).as_deref() == Some(vsdx_vsd::VALUE_THEMED)
}

/// styleFillHex returns the effective fill hex of st as read shows it,
/// a theme value included, and false when the fill is none, themed
/// and not derived, or unresolvable.
pub(crate) fn style_fill_hex(st: &StyleShape) -> Option<String> {
    if style_pattern_is(st, vsdx_vsd::CELL_FILL_PATTERN, 0.0)
        || style_pattern_themed(st, vsdx_vsd::CELL_FILL_PATTERN)
    {
        return None;
    }
    if style_stored_cell(st, vsdx_vsd::CELL_FILL_PATTERN).is_some() {
        style_number_cell(st, vsdx_vsd::CELL_FILL_PATTERN)?;
    }
    style_color_cell(st, vsdx_vsd::CELL_FILL_FOREGND)
}

/// styleNumberCell returns the effective number of cell name of st, a
/// theme value included (inherit.Resolver.Effective), and false when
/// it is absent, themed and not derived, or not a number.
pub(crate) fn style_number_cell(st: &StyleShape, name: &str) -> Option<f64> {
    let v = style_stored_cell(st, name)?;
    if v == vsdx_vsd::VALUE_THEMED {
        return None;
    }
    vsdx_vsd::number(&v)
}

/// styleStoredCell returns the effective V of cell name of st as read
/// shows it: the stored value, or for a Themed cell its theme value
/// when derived ("Themed" when not), and false when no sheet stores it.
pub(crate) fn style_stored_cell(st: &StyleShape, name: &str) -> Option<String> {
    let (cell, _, ok, _) = st.res.effective(
        st.shape.as_deref(),
        &vsdx_sheet::shape_cell(name.to_string()),
    );
    ok.then_some(cell.v.into_owned())
}

/// styleInheritedCell returns the V of cell name as st would show it
/// without a cell of its own (its master shape's, then its style
/// chain's), and whether any sheet on that chain stores it.
pub(crate) fn style_inherited_cell(st: &StyleShape, name: &str) -> Option<String> {
    st.shape.as_ref()?;
    style_stored_cell(&style_inherited_shape(st), name)
}

/// styleInheritedShape returns st as it would be without a cell of its
/// own: the same shape with its sheet left out, so the style helpers
/// (styleStoredCell, styleNumberCell, styleColorCell, textBgOf) give
/// its master's cells, then its style chain's. st.shape is not nil.
pub(crate) fn style_inherited_shape(st: &StyleShape) -> Rc<StyleShape> {
    let own = st.shape.as_deref().cloned().unwrap_or_default();
    *own.sheet.borrow_mut() = None;
    Rc::new(StyleShape {
        shape: Some(Rc::new(own)),
        ..st.clone()
    })
}

/// styleColorCell returns the effective colour of cell name of st in
/// upper-case hex, a theme value included, and false when it is
/// absent, themed and not derived, or unresolvable.
pub(crate) fn style_color_cell(st: &StyleShape, name: &str) -> Option<String> {
    let v = style_stored_cell(st, name)?;
    if v == vsdx_vsd::VALUE_THEMED {
        return None;
    }
    st.res.doc()?.color(&v)
}

/// styleRefused reports whether the effective cell name of st may
/// not be written: its formula is outside formula.Allowed. It
/// returns the cell for the formula refusal form.
pub(crate) fn style_refused(st: &StyleShape, name: &str) -> Option<FormulaCell> {
    let (cell, _) = st.res.cell(
        st.shape.as_deref(),
        &vsdx_sheet::shape_cell(name.to_string()),
    )?;
    if vsdx_formula::allowed(&cell.f) {
        return None;
    }
    Some(FormulaCell {
        name: name.to_string(),
        formula: cell.f.into_owned(),
    })
}

/// styleSetName writes name as the Name and NameU attributes of st's
/// shape, removing both when name is empty. The name the input's shape
/// showed (its stored Name, or none for "") puts back the input's own
/// Name and NameU bytes instead (R2(b), hunt7 #9), so a rename and its
/// opposite write nothing and keep a universal name that differs.
pub(crate) fn style_set_name(
    ws: &vsdx_edit::Workspace,
    st: &StyleShape,
    name: &str,
) -> std::result::Result<(), gostd::Error> {
    let Some(node) = st.node else { return Ok(()) };
    let h = ws.core().target(&st.part, &st.addr, &[node]);
    let orig = h.original_attr(node, "Name");
    if orig.is_some() != name.is_empty() && orig.unwrap_or_default() == name {
        match h.restore_attr(node, "Name") {
            Ok(()) => return h.restore_attr(node, "NameU"),
            Err(e) if !e.is(&ooxml_edit::err_not_input()) => return Err(e),
            Err(_) => {}
        }
    }
    let shape = ooxml_edit::Path::default();
    if name.is_empty() {
        h.remove_attr(&shape, "NameU")?;
        return h.remove_attr(&shape, "Name");
    }
    h.set_attr(&shape, "NameU", name)?;
    h.set_attr(&shape, "Name", name)
}
