use crate::*;

/// fillCells returns the cells a fill that is not "none" stores
/// (docs/contract.md §3, Pattern fills), in Visio's order: FillForegnd
/// hex, then FillBkgnd hex with FillBkgndTrans 0 or, for a clear
/// background, FillBkgndTrans 1, then FillPattern (1 for a solid fill,
/// the pattern number otherwise). A solid fill writes no background.
pub(crate) fn fill_cells(f: &PaintSpec, hex: &str) -> Vec<vsdx_edit::EditCell> {
    let cell = |n: &str, v: &str| vsdx_edit::EditCell {
        n: n.into(),
        v: v.into(),
        ..Default::default()
    };
    let mut cells = vec![cell(vsdx_vsd::CELL_FILL_FOREGND, hex)];
    if f.pattern.is_empty() {
        cells.push(cell(vsdx_vsd::CELL_FILL_PATTERN, "1"));
        return cells;
    }
    if f.bg_none {
        cells.push(cell(vsdx_vsd::CELL_FILL_BKGND_TRANS, "1"));
    } else {
        cells.push(cell(vsdx_vsd::CELL_FILL_BKGND, &f.bg_hex));
        cells.push(cell(vsdx_vsd::CELL_FILL_BKGND_TRANS, "0"));
    }
    cells.push(cell(vsdx_vsd::CELL_FILL_PATTERN, &f.pattern));
    cells
}

/// styleFillMatches reports whether st already shows the fill f with
/// colour hex, as read shows it: the same foreground; for a solid f a
/// FillPattern read shows as solid (1, or none stored; read leaves a
/// gradient out, so a solid fill on one is a change, ruling D10);
/// for a pattern the same FillPattern and the same background (clear
/// when the effective FillBkgndTrans is at least 1, else the
/// effective FillBkgnd with no transparency).
pub(crate) fn style_fill_matches(st: &StyleShape, f: &PaintSpec, hex: &str) -> bool {
    if style_fill_hex(st).as_deref() != Some(hex) {
        return false;
    }
    // read shows {"hex"} alone for FillPattern 1 and for a
    // FillPattern no sheet stores, so a solid fill matches only
    // those; a gradient (25 to 40) and a number MS-VSDX does not
    // define read as no fill (read's paintFill), so a solid fill on
    // them is written. style_fill_hex already refused a themed or
    // non-numeric pattern.
    let mut got = 1.0;
    if style_stored_cell(st, vsdx_vsd::CELL_FILL_PATTERN).is_some() {
        let Some(n) = style_number_cell(st, vsdx_vsd::CELL_FILL_PATTERN) else {
            return false;
        };
        got = n;
    }
    if f.pattern.is_empty() {
        return got == 1.0;
    }
    if got != vsdx_vsd::number(&f.pattern).unwrap_or_default() {
        return false;
    }
    let trans = style_number_cell(st, vsdx_vsd::CELL_FILL_BKGND_TRANS).unwrap_or_default();
    if f.bg_none {
        return trans >= 1.0;
    }
    trans == 0.0 && style_color_cell(st, vsdx_vsd::CELL_FILL_BKGND).as_deref() == Some(&f.bg_hex)
}
