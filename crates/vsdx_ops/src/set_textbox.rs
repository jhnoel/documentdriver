use crate::*;

/// The control handle row Visio's Dynamic connector moves its text
/// with: section Control (as Visio stores it and the schema names it,
/// Control_Type), row TextPosition, which formulas name
/// Controls.TextPosition.
pub(crate) const CONTROL_SECTION: &str = "Control";

pub(crate) const TEXT_POSITION_ROW: &str = "TextPosition";

/// textBoxWrite is what a text_block box or angle writes: shape-level
/// cells, and the Controls.TextPosition row cells when the shape's text
/// pin follows that control handle.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextBoxWrite {
    pub(crate) cells: Vec<vsdx_edit::EditCell>,
    pub(crate) control: Vec<vsdx_edit::EditCell>,
}

/// textBoxCells builds the writes that put the text block of st (the
/// shape at addr, address a) at tb.Box and tb.Angle (the plan's units
/// scaled by scale; a member left out keeps its value), through
/// place.TextCellsFor: the block pinned at its centre. Nothing is
/// written when the box and angle read shows already equal the wanted
/// ones (in read's rounding), whatever their size; a different box
/// whose width or height is not positive is invalid_operation at
/// text_block.box. Each cell is written in Visio's form: a
/// plain value, TxtLocPinX and TxtLocPinY with Visio's TxtWidth*0.5 and
/// TxtHeight*0.5 formulas, and, on a shape whose TxtPinX and TxtPinY
/// follow Controls.TextPosition (the Dynamic connector), the control's
/// X and Y, with the pins and the control's XDyn and YDyn as
/// inherited caches (F="Inh"), as Visio stores a connector whose text
/// was moved. A cell bound to another formula refuses (the Formulas
/// rule, operation_failed at text_block).
pub(crate) fn text_box_cells(
    ws: &vsdx_edit::Workspace,
    st: &StyleShape,
    a: &vsdx_vsd::Address,
    addr: &str,
    tb: &TextBlockSpec,
    scale: f64,
) -> std::result::Result<TextBoxWrite, gostd::Error> {
    let mut out = TextBoxWrite::default();
    let page_addr = vsdx_vsd::page_id(a.container, a.page_dup);
    let pg = add_load_page(ws, &st.res, a.container, a.page_dup)?;
    let wanted = std::collections::BTreeMap::from([(addr.to_string(), true)]);
    let loc = add_locate(ws, &pg, &page_addr, &wanted, &st.res)
        .remove(addr)
        .filter(|loc| loc.ok);
    let Some(loc) = loc else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "text_block.box",
            "{addr}: its transform is not derived, so its text cannot be placed"
        )
        .into());
    };
    let cells_for = |b: geom::GeomBox| {
        vsdx_place::text_cells_for(b, &loc.t, loc.f, pg.height).map_err(|e| {
            gostd::Error::from(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "text_block.box",
                "{addr}: {e}"
            ))
        })
    };
    let cur = current_text_cells(st, &loc.t);
    let cur_box = vsdx_place::text_box(cur, &loc.t, loc.f, pg.height);
    let mut want = cur_box;
    let plan = (!tb.box_.is_empty()).then_some(tb.box_.as_slice());
    if let Some(b) = plan {
        let at = |i: usize| b.get(i).copied().unwrap_or_default() * scale;
        want = geom::GeomBox {
            x: at(0),
            y: at(1),
            w: at(2),
            h: at(3),
            rot: cur_box.rot,
            ..Default::default()
        };
    }
    if let Some(angle) = tb.angle {
        want.rot = geom::norm_deg(angle);
    }
    // box_same reports whether the plan's box member i is v as read shows
    // it in the plan's units (shown_length); a box the plan leaves out
    // keeps its value.
    let box_same = |i: usize, v: f64| {
        plan.is_none_or(|b| b.get(i).is_some_and(|&m| shown_length(m, scale, v)))
    };
    let rot_same =
        geom::format_num(geom::norm_deg(want.rot)) == geom::format_num(geom::norm_deg(cur_box.rot));
    let size_same = box_same(2, cur_box.w) && box_same(3, cur_box.h) && rot_same;
    if size_same && box_same(0, cur_box.x) && box_same(1, cur_box.y) {
        return Ok(out);
    }
    if plan.is_some_and(|b| !box_ok(b)) {
        return Err(cli::err!(
            cli::CODE_INVALID_OPERATION,
            "text_block.box",
            "{addr}: {BOX_RULE}"
        )
        .into());
    }
    let mut next = cells_for(want)?;
    // What the plan keeps as read shows it keeps its stored cells exactly:
    // the size (and so the local pin), the angle, the centre. centre_same
    // compares the plan's centre on one axis with the current one in
    // read's form (the plan's units).
    let centre_same =
        |i: usize, v: f64| plan.is_none_or(|b| shown_length(b[i] + b[i + 2] / 2.0, scale, v));
    if size_same {
        let (pin_x, pin_y) = (next.pin_x, next.pin_y);
        next = vsdx_place::TextCells {
            pin_x,
            pin_y,
            ..cur
        };
        if centre_same(0, cur_box.x + cur_box.w / 2.0)
            && centre_same(1, cur_box.y + cur_box.h / 2.0)
        {
            (next.pin_x, next.pin_y) = (cur.pin_x, cur.pin_y);
        } else {
            // Only the centre moves: shift the pin by the move, in the
            // shape's local space. An axis the plan keeps as read shows it
            // keeps its exact place (no drift from read's rounding).
            let x = if box_same(0, cur_box.x) {
                cur_box.x
            } else {
                want.x
            };
            let y = if box_same(1, cur_box.y) {
                cur_box.y
            } else {
                want.y
            };
            let moved = cells_for(geom::GeomBox {
                x,
                y,
                w: cur_box.w,
                h: cur_box.h,
                rot: cur_box.rot,
                ..Default::default()
            })?;
            let from = cells_for(cur_box)?;
            (next.pin_x, next.pin_y) = (
                cur.pin_x + moved.pin_x - from.pin_x,
                cur.pin_y + moved.pin_y - from.pin_y,
            );
        }
    }
    let mut refused = Vec::new();
    let mut put = |name: &str, v: f64, old: f64, visio_formula: &str| {
        // A cell some sheet stores with the wanted value is kept; one no
        // sheet stores is written even at Visio's default, as Visio stores
        // every text transform cell of moved text (and LibreOffice reads an
        // absent TxtPinX as 0, not Width*0.5).
        let val = vsdx_vsd::format_inches(v);
        if val == vsdx_vsd::format_inches(old)
            && st
                .res
                .cell(
                    st.shape.as_deref(),
                    &vsdx_sheet::shape_cell(name.to_string()),
                )
                .is_some()
        {
            return;
        }
        let (f, origin) = text_cell_formula(st, name);
        let formula =
            if !visio_formula.is_empty() && ascii::equal_fold(&f.replace(' ', ""), visio_formula) {
                // The value follows from the size; keep the formula (its cache
                // on an instance, as Visio does).
                if origin == vsdx_inherit::LOCAL {
                    f
                } else {
                    vsdx_vsd::FORMULA_INHERITED.to_string()
                }
            } else if f.is_empty() || vsdx_formula::allowed(&f) {
                visio_formula.to_string()
            } else {
                refused.push(FormulaCell {
                    name: name.to_string(),
                    formula: f,
                });
                return;
            };
        out.cells.push(vsdx_edit::EditCell {
            f: formula,
            ..value_cell(name, val)
        });
    };
    put(vsdx_vsd::CELL_TXT_WIDTH, next.w, cur.w, "");
    put(vsdx_vsd::CELL_TXT_HEIGHT, next.h, cur.h, "");
    put(
        vsdx_vsd::CELL_TXT_LOC_PIN_X,
        next.loc_pin_x,
        cur.loc_pin_x,
        "TxtWidth*0.5",
    );
    put(
        vsdx_vsd::CELL_TXT_LOC_PIN_Y,
        next.loc_pin_y,
        cur.loc_pin_y,
        "TxtHeight*0.5",
    );
    put(vsdx_vsd::CELL_TXT_ANGLE, next.angle, cur.angle, "");
    let follows = |name: &str| follows_text_position(&text_cell_formula(st, name).0);
    if follows(vsdx_vsd::CELL_TXT_PIN_X) && follows(vsdx_vsd::CELL_TXT_PIN_Y) {
        let (x, y) = (
            vsdx_vsd::format_inches(next.pin_x),
            vsdx_vsd::format_inches(next.pin_y),
        );
        if x != vsdx_vsd::format_inches(cur.pin_x) || y != vsdx_vsd::format_inches(cur.pin_y) {
            let cached = |n: &str, v: &str| vsdx_edit::EditCell {
                f: vsdx_vsd::FORMULA_INHERITED.to_string(),
                ..value_cell(n, v)
            };
            out.control = vec![
                value_cell("X", x.as_str()),
                value_cell("Y", y.as_str()),
                cached("XDyn", &x),
                cached("YDyn", &y),
            ];
            out.cells.extend([
                cached(vsdx_vsd::CELL_TXT_PIN_X, &x),
                cached(vsdx_vsd::CELL_TXT_PIN_Y, &y),
            ]);
        }
    } else {
        put(vsdx_vsd::CELL_TXT_PIN_X, next.pin_x, cur.pin_x, "");
        put(vsdx_vsd::CELL_TXT_PIN_Y, next.pin_y, cur.pin_y, "");
    }
    if !refused.is_empty() {
        formula_refusal(addr, "text_block", &refused)?;
    }
    Ok(out)
}

/// currentTextCells returns st's effective text transform cells, a cell
/// no sheet stores taking Visio's default (place.DefaultText), as read
/// derives them.
pub(crate) fn current_text_cells(
    st: &StyleShape,
    t: &vsdx_place::Transform,
) -> vsdx_place::TextCells {
    let mut c = vsdx_place::default_text(t);
    let num = |name: &str, def: f64| style_number_cell(st, name).unwrap_or(def);
    c.w = num(vsdx_vsd::CELL_TXT_WIDTH, c.w);
    c.h = num(vsdx_vsd::CELL_TXT_HEIGHT, c.h);
    c.pin_x = num(vsdx_vsd::CELL_TXT_PIN_X, c.pin_x);
    c.pin_y = num(vsdx_vsd::CELL_TXT_PIN_Y, c.pin_y);
    c.loc_pin_x = num(vsdx_vsd::CELL_TXT_LOC_PIN_X, c.w / 2.0);
    c.loc_pin_y = num(vsdx_vsd::CELL_TXT_LOC_PIN_Y, c.h / 2.0);
    c.angle = num(vsdx_vsd::CELL_TXT_ANGLE, 0.0);
    c
}

/// textCellFormula returns the formula that governs cell name of st and
/// where the cell is stored: the shape's own formula, or for a cell the
/// shape stores only as an inherited cache (F="Inh") or does not store,
/// the formula of its master or style.
pub(crate) fn text_cell_formula(st: &StyleShape, name: &str) -> (String, vsdx_inherit::Origin) {
    let key = vsdx_sheet::shape_cell(name.to_string());
    let Some((c, origin)) = st.res.cell(st.shape.as_deref(), &key) else {
        return Default::default();
    };
    if origin != vsdx_inherit::INHERITED && !ascii::equal_fold(&c.f, vsdx_vsd::FORMULA_INHERITED) {
        return (c.f.into_owned(), origin);
    }
    match st
        .res
        .cell(style_inherited_shape(st).shape.as_deref(), &key)
    {
        Some((below, origin)) => (below.f.into_owned(), origin),
        None => (String::new(), origin),
    }
}

/// followsTextPosition reports whether formula f sets a text pin from
/// the Controls.TextPosition handle (the Dynamic connector's
/// SETATREF(Controls.TextPosition) and SETATREF(Controls.TextPosition.Y)).
pub(crate) fn follows_text_position(f: &str) -> bool {
    ascii::lower(f).contains("controls.textposition")
}
