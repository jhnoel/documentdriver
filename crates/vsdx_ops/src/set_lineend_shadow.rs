use crate::*;

/// styleIsConnector reports whether st is a 1-D shape (it has an
/// effective BeginX cell), the kind read shows as connector.
pub(crate) fn style_is_connector(st: &StyleShape) -> bool {
    st.res
        .cell(
            st.shape.as_deref(),
            &vsdx_sheet::shape_cell(vsdx_vsd::CELL_BEGIN_X),
        )
        .is_some()
}

/// styleIsOpenPath reports whether st is a master-less shape whose
/// geometry is an open polyline or curve in the form vsdx writes
/// (path.Parse), the shapes read shows line ends on besides connectors.
pub(crate) fn style_is_open_path(st: &StyleShape) -> bool {
    if st
        .shape
        .as_ref()
        .is_none_or(|s| s.has_master.get() || s.has_m_shape.get())
    {
        return false;
    }
    vsdx_path::parse(st.node)
        .is_some_and(|g| (g.kind == vsdx_path::POLYLINE || g.kind == vsdx_path::CURVE) && !g.closed)
}

/// lineEndCells returns the cells that write line.begin and line.end
/// of s on st (docs/contract.md §3, Line ends): a name maps to its
/// stored index, an index "0" to vsd.ArrowMax is stored as given, any
/// other string is accepted only when it equals the shown arrow (and
/// then writes nothing), a size left out keeps the size, and a value
/// equal to the effective one writes nothing. An arrow equal to the one
/// the shape inherits (without its own cell) is marked Inherits, so a
/// cell an earlier op of the plan made is removed. Any other arrow is
/// invalid_operation at the field. A line end on a shape that is
/// neither a connector nor an open path, and a cell bound to a formula
/// vsdx does not evaluate, are operation_failed at the field.
pub(crate) fn line_end_cells(
    st: &StyleShape,
    s: &ObjectSetSpec,
) -> std::result::Result<Vec<vsdx_edit::EditCell>, gostd::Error> {
    let Some(line) = &s.line else {
        return Ok(Vec::new());
    };
    let mut cells = Vec::new();
    for (spec, field, arrow, size) in [
        (
            &line.begin,
            "line.begin",
            vsdx_vsd::CELL_BEGIN_ARROW,
            vsdx_vsd::CELL_BEGIN_ARROW_SIZE,
        ),
        (
            &line.end,
            "line.end",
            vsdx_vsd::CELL_END_ARROW,
            vsdx_vsd::CELL_END_ARROW_SIZE,
        ),
    ] {
        let Some(spec) = spec else { continue };
        if !style_is_connector(st) && !style_is_open_path(st) {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                field,
                "{} is not a connector or an open path: line ends apply to connectors (1-D shapes) and open polylines and curves only",
                st.addr
            )
            .into());
        }
        let cur_key = arrow_key(style_stored_cell(st, arrow).as_deref());
        let inh_key = arrow_key(style_inherited_cell(st, arrow).as_deref());
        let max = vsdx_vsd::ARROW_MAX;
        let want = match vsdx_vsd::arrow_stored(&spec.arrow) {
            Some(want) => want,
            None if spec.arrow == cur_key && !cur_key.is_empty() => cur_key.clone(),
            None => {
                let names: Vec<&str> = vsdx_vsd::ARROW_INDEX.keys().copied().collect();
                return Err(cli::err!(
                    cli::CODE_INVALID_OPERATION,
                    field,
                    "arrow {} is neither a name nor an index from 0 to {max}",
                    gostd::fmt::q(&spec.arrow)
                )
                .with_hint(format!(
                    "names: {}; or an index \"0\" to \"{max}\"",
                    names.join(", ")
                ))
                .into());
            }
        };
        if want != cur_key {
            allow_write(st, arrow, field)?;
            cells.push(vsdx_edit::EditCell {
                inherits: want == inh_key,
                ..value_cell(arrow, want)
            });
        }
        if let Some(n) = spec.size
            && style_number_cell(st, size) != Some(n)
        {
            allow_write(st, size, field)?;
            cells.push(value_cell(size, geom::format_num(n)));
        }
    }
    Ok(cells)
}

/// arrowKey returns the stored arrow index v (None when absent) in the
/// form lineEndCells compares: its number in FormatInches digits, "0"
/// for an absent cell (no arrowhead), "" for a value that is not a
/// number.
pub(crate) fn arrow_key(v: Option<&str>) -> String {
    let Some(v) = v else { return "0".to_string() };
    vsdx_vsd::number(v)
        .map(vsdx_vsd::format_inches)
        .unwrap_or_default()
}

/// shadowCells returns the cells that write the shadow of s on st
/// (docs/contract.md §3, Shadows): "none" stores ShdwPattern 0; an
/// object stores ShdwPattern 1, ShdwForegnd, ShdwForegndTrans,
/// ShapeShdwType 1 and the offsets (inches, y up), each only when the
/// shown value differs. On an object with no shadow every member is
/// needed. The cells are marked through markInherits, and "none"
/// removes the members an earlier op of the plan made. A connector,
/// and a cell bound to a formula vsdx does not evaluate, are
/// operation_failed at shadow.
pub(crate) fn shadow_cells(
    st: &StyleShape,
    s: &ObjectSetSpec,
    scale: f64,
) -> std::result::Result<Vec<vsdx_edit::EditCell>, gostd::Error> {
    let Some(sh) = &s.shadow else {
        return Ok(Vec::new());
    };
    if style_is_connector(st) {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "shadow",
            "{} is a connector: shadow applies to shapes and groups",
            st.addr
        )
        .into());
    }
    let ppi = vsdx_vsd::POINTS_PER_INCH as f64;
    let shown =
        style_number_cell(st, vsdx_vsd::CELL_SHDW_PATTERN).is_some_and(|pattern| pattern != 0.0);
    let mut cells = Vec::new();
    let mut add = |name: &str, v: String| -> std::result::Result<(), gostd::Error> {
        allow_write(st, name, "shadow")?;
        cells.push(value_cell(name, v));
        Ok(())
    };
    if sh.none {
        if shown {
            add(vsdx_vsd::CELL_SHDW_PATTERN, "0".to_string())?;
            // A shadow shown again needs all its members, so those an
            // earlier op of the plan made go.
            cells.extend(drop_cells(&[
                vsdx_vsd::CELL_SHDW_FOREGND,
                vsdx_vsd::CELL_SHDW_FOREGND_TRANS,
                vsdx_vsd::CELL_SHAPE_SHDW_TYPE,
                vsdx_vsd::CELL_SHAPE_SHDW_OFFSET_X,
                vsdx_vsd::CELL_SHAPE_SHDW_OFFSET_Y,
            ]));
        }
        return Ok(mark_inherits(st, &cells));
    }
    if !shown {
        let mut missing = Vec::new();
        if sh.color.is_empty() {
            missing.push("color");
        }
        if sh.transparency.is_none() {
            missing.push("transparency");
        }
        if sh.offset.is_empty() {
            missing.push("offset");
        }
        if !missing.is_empty() {
            let missing = missing.join(", ");
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "shadow",
                "{} shows no shadow: shadow needs {missing}",
                st.addr
            )
            .into());
        }
        add(vsdx_vsd::CELL_SHDW_PATTERN, "1".to_string())?;
    }
    if !sh.color.is_empty()
        && style_color_cell(st, vsdx_vsd::CELL_SHDW_FOREGND).as_ref() != Some(&sh.color)
    {
        add(vsdx_vsd::CELL_SHDW_FOREGND, sh.color.clone())?;
    }
    if let Some(trans) = sh.transparency {
        let got = style_number_cell(st, vsdx_vsd::CELL_SHDW_FOREGND_TRANS);
        if !got.is_some_and(|got| geom::format_num(got * 100.0) == geom::format_num(trans)) {
            add(
                vsdx_vsd::CELL_SHDW_FOREGND_TRANS,
                vsdx_vsd::format_inches(trans / 100.0),
            )?;
        }
    }
    if let &[dx, dy] = sh.offset.as_slice() {
        if style_number_cell(st, vsdx_vsd::CELL_SHAPE_SHDW_TYPE) != Some(1.0) {
            add(vsdx_vsd::CELL_SHAPE_SHDW_TYPE, "1".to_string())?;
        }
        if !style_number_cell(st, vsdx_vsd::CELL_SHAPE_SHDW_OFFSET_X)
            .is_some_and(|x| shown_length(dx, scale, x * ppi))
        {
            add(
                vsdx_vsd::CELL_SHAPE_SHDW_OFFSET_X,
                vsdx_vsd::format_inches(dx * scale / ppi),
            )?;
        }
        if !style_number_cell(st, vsdx_vsd::CELL_SHAPE_SHDW_OFFSET_Y)
            .is_some_and(|y| shown_length(dy, scale, -y * ppi))
        {
            add(
                vsdx_vsd::CELL_SHAPE_SHDW_OFFSET_Y,
                vsdx_vsd::format_inches(-(dy * scale) / ppi),
            )?;
        }
    }
    Ok(mark_inherits(st, &cells))
}

/// addExtras writes the line ends, shadow and text block of an
/// object.add on the shape it added (changed[0]) through setStyle and
/// setTextBlock, so object.add and object.set share one write and one
/// set of refusals. A connector
/// added with kind connector has no arrowheads unless s gives them.
pub(crate) fn add_extras(
    ws: &vsdx_edit::Workspace,
    s: &ObjectAddSpec,
    changed: &[String],
    aliases: &std::collections::BTreeMap<String, String>,
    units: &str,
) -> std::result::Result<(), gostd::Error> {
    let ends = s
        .line
        .as_ref()
        .filter(|l| l.begin.is_some() || l.end.is_some());
    let Some(at) = changed.first() else {
        return Ok(());
    };
    if ends.is_none() && s.shadow.is_none() && s.text_block.is_none() {
        return Ok(());
    }
    let set = ObjectSetSpec {
        at: at.clone(),
        shadow: s.shadow.clone(),
        text_block: s.text_block.clone(),
        line: ends.map(|l| LineSpec {
            begin: l.begin.clone(),
            end: l.end.clone(),
            ..Default::default()
        }),
        ..Default::default()
    };
    set_style(ws, &set, aliases, units)?;
    set_text_block(ws, &set, aliases, units)?;
    Ok(())
}
