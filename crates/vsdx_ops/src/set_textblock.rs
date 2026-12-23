use crate::*;
use std::sync::LazyLock;

/// valignCells maps text_block.valign to the stored VerticalAlign.
pub(crate) static VALIGN_CELLS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([("bottom", "2"), ("middle", "1"), ("top", "0")])
    });

/// marginCells are the margin cells in cli::Sides order.
pub(crate) static MARGIN_CELLS: [&str; 4] =
    ["LeftMargin", "TopMargin", "RightMargin", "BottomMargin"];

/// setTextBlock applies s.TextBlock to the shape at s.At (resolved
/// through aliases) and returns the changed address when it wrote
/// anything: box and angle through textBoxCells; valign as VerticalAlign 0, 1 or 2; insets (in the plan's
/// units) as LeftMargin, TopMargin, RightMargin and BottomMargin in
/// inches with U="PT", the form Visio stores; background "none" as
/// TextBkgnd 0 (and TextBkgndTrans 0 when one is stored that is not),
/// a colour as TextBkgnd #RRGGBB with TextBkgndTrans the transparency
/// as a fraction (0 when none is given). A cell whose shown value
/// already equals the wanted one is not written, so writing back what
/// read shows changes nothing. A cell whose effective formula is
/// outside formula.Allowed refuses with operation_failed at
/// text_block, before anything is written; the shape refusals are
/// setStyle's (loadStyleShape, shapeRefusal), and a picture or kind
/// other is operation_failed at at.
pub(crate) fn set_text_block(
    ws: &vsdx_edit::Workspace,
    s: &ObjectSetSpec,
    aliases: &std::collections::BTreeMap<String, String>,
    units: &str,
) -> std::result::Result<(Vec<String>, String), gostd::Error> {
    let Some(tb) = &s.text_block else {
        return Ok(Default::default());
    };
    let addr = resolve_shape(&s.at, aliases)?;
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
    let ppi = vsdx_vsd::POINTS_PER_INCH as f64;
    let scale = if units == "in" { ppi } else { 1.0 };
    let mut cells = Vec::new();
    // Each member's cells are marked through mark_inherits on their own.
    if !tb.v_align.is_empty() {
        let v = VALIGN_CELLS
            .get(tb.v_align.as_str())
            .copied()
            .unwrap_or_default();
        if !style_stored_cell(&st, vsdx_vsd::CELL_VERTICAL_ALIGN)
            .is_some_and(|got| number_equals(&got, v))
        {
            cells = mark_inherits(&st, &[value_cell(vsdx_vsd::CELL_VERTICAL_ALIGN, v)]);
        }
    }
    let mut member = Vec::new();
    let insets = tb.insets.unwrap_or_default().given();
    for (m, name) in insets.into_iter().zip(MARGIN_CELLS) {
        let Some(m) = m else { continue };
        if style_number_cell(&st, name).is_some_and(|got| shown_length(m, scale, got * ppi)) {
            continue;
        }
        let v = vsdx_vsd::format_inches(m * scale / ppi);
        member.push(vsdx_edit::EditCell {
            u: "PT".to_string(),
            ..value_cell(name, v)
        });
    }
    cells.extend(mark_inherits(&st, &member));
    member.clear();
    if let Some(bg) = &tb.background {
        let cur = text_bg_of(&st);
        if bg.none {
            if !cur.is_some_and(|c| c.none) {
                member.push(value_cell(vsdx_vsd::CELL_TEXT_BKGND, "0"));
                // A colour set again writes its transparency, so one an
                // earlier op of the plan made goes.
                member.extend(drop_cells(&[vsdx_vsd::CELL_TEXT_BKGND_TRANS]));
            }
        } else {
            if !cur.is_some_and(|c| !c.none && c.hex == bg.hex) {
                member.push(value_cell(vsdx_vsd::CELL_TEXT_BKGND, &bg.hex));
            }
            let trans = bg.transparency.unwrap_or(0.0);
            let same = match style_number_cell(&st, vsdx_vsd::CELL_TEXT_BKGND_TRANS) {
                Some(got) => geom::format_num(got * 100.0) == geom::format_num(trans),
                None => trans == 0.0,
            };
            if !same {
                member.push(value_cell(
                    vsdx_vsd::CELL_TEXT_BKGND_TRANS,
                    gostd::strconv::format_float(trans / 100.0, 'f', -1, 64),
                ));
            }
        }
    }
    cells.extend(mark_inherits(&st, &member));
    for c in cells.iter().filter(|c| !c.drop) {
        allow_write(&st, &c.n, "text_block")?;
    }
    let mut control = Vec::new();
    if !tb.box_.is_empty() || tb.angle.is_some() {
        // The box's cells are checked against the Formulas rule as they are
        // built (text_box_cells keeps Visio's own formulas).
        let w = text_box_cells(ws, &st, &a, &addr, tb, scale)?;
        cells.extend(w.cells);
        control = w.control;
    }
    if cells.is_empty() && control.is_empty() {
        return Ok(Default::default());
    }
    ws.set_cells(&addr, &cells)?;
    if !control.is_empty() {
        ws.set_row_cells(&addr, CONTROL_SECTION, TEXT_POSITION_ROW, &control)?;
    }
    Ok((vec![addr], String::new()))
}

/// numberEquals reports whether the stored value got is the number v.
pub(crate) fn number_equals(got: &str, v: &str) -> bool {
    matches!((vsdx_vsd::number(got), vsdx_vsd::number(v)), (Some(g), Some(w)) if g == w)
}

/// textBg is a shape's effective text background: none, or a colour.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextBg {
    pub(crate) none: bool,
    pub(crate) hex: String,
}

/// textBgOf returns the effective TextBkgnd of st (vsd.TextBackground,
/// an index resolved through the document's colours); false when no
/// sheet stores it, it is themed, or it does not resolve.
pub(crate) fn text_bg_of(st: &StyleShape) -> Option<TextBg> {
    let v = style_stored_cell(st, vsdx_vsd::CELL_TEXT_BKGND)?;
    let (none, hex, index) = vsdx_vsd::text_background(&v)?;
    if none {
        return Some(TextBg {
            none: true,
            hex: String::new(),
        });
    }
    let hex = if index >= 0 {
        st.res.doc()?.color(&index.to_string())?
    } else {
        hex
    };
    Some(TextBg { none: false, hex })
}
