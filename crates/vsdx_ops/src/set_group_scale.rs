use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// groupScaleCells are the cells of a group's child that Visio's Group
/// command binds to the group's size.
pub(crate) static GROUP_SCALE_CELLS: &[&str] = &[
    "PinX", "PinY", "Width", "Height", "BeginX", "BeginY", "EndX", "EndY",
];

/// scaleGroupChildren evaluates, after s.Box resized the group at
/// s.At, the children cells whose own formula is Visio's
/// Sheet.<group>!Width*k or Sheet.<group>!Height*k (groupScaleFormula):
/// each gets the group's new Width or Height times k, and the child's
/// dependents are recomputed (RecomputeShapeFixed); a child that is itself a
/// group scales its children in turn. A cell with any other formula
/// keeps its value, as the contract's group rule says. written names
/// the group cells the resize wrote: an axis whose Width or Height it
/// left unwritten (ruling D12) writes no child cell of that axis, and a
/// child cell is written only when its new value differs from the
/// stored one in read's form (ruling C-batch3-5). The cells of a
/// changed axis are all written or the op is refused: a child whose
/// dependents cannot be recomputed is refused as D12 refuses a
/// formula-bound cell (formulaRefusal at the box field). It returns
/// the children it changed.
pub(crate) fn scale_group_children(
    ws: &Rc<vsdx_edit::Workspace>,
    s: &ObjectSetSpec,
    aliases: &std::collections::BTreeMap<String, String>,
    written: &[String],
) -> std::result::Result<Vec<String>, gostd::Error> {
    if s.box_.is_none() {
        return Ok(Vec::new());
    }
    let addr = resolve_shape(&s.at, aliases)?;
    let has = |name: &str| written.iter().any(|w| w == name);
    let axes = ScaleAxes {
        width: has(vsdx_vsd::CELL_WIDTH),
        height: has(vsdx_vsd::CELL_HEIGHT),
    };
    scale_group(ws, &addr, axes, &transform_field(s), 0)
}

/// scaleAxes says which of a group's size components a resize wrote.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ScaleAxes {
    pub(crate) width: bool,
    pub(crate) height: bool,
}

impl ScaleAxes {
    /// has reports whether side ("Width" or "Height", groupScaleFormula's)
    /// is a written component.
    pub(crate) fn has(self, side: &str) -> bool {
        if side == vsdx_vsd::CELL_WIDTH {
            self.width
        } else {
            self.height
        }
    }
}

/// shownInches reports whether inch values a and the stored value v
/// read the same in read's form (geom.FormatNum of points).
pub(crate) fn shown_inches(a: f64, v: &str) -> bool {
    let per_inch = vsdx_vsd::POINTS_PER_INCH as f64;
    vsdx_vsd::number(v)
        .is_some_and(|old| geom::format_num(a * per_inch) == geom::format_num(old * per_inch))
}

/// scaleGroup scales the children of the group at addr on the axes
/// written (scaleGroupChildren), depth levels below the resized group;
/// field is the plan field a refusal is reported at.
pub(crate) fn scale_group(
    ws: &Rc<vsdx_edit::Workspace>,
    addr: &str,
    axes: ScaleAxes,
    field: &str,
    depth: i64,
) -> std::result::Result<Vec<String>, gostd::Error> {
    if depth > 64 || (!axes.width && !axes.height) {
        return Ok(Vec::new());
    }
    let Ok(a) = vsdx_vsd::parse(addr) else {
        return Ok(Vec::new());
    };
    let Ok(st) = load_style_shape(ws, &a, addr) else {
        return Ok(Vec::new());
    };
    let is_group = |n: Node| n.attr("Type").as_deref() == Some(vsdx_vsd::SHAPE_TYPE_GROUP);
    let Some(node) = st.node.filter(|&n| is_group(n)) else {
        return Ok(Vec::new());
    };
    let gw = style_number_cell(&st, vsdx_vsd::CELL_WIDTH);
    let gh = style_number_cell(&st, vsdx_vsd::CELL_HEIGHT);
    let (Some(gw), Some(gh)) = (gw, gh) else {
        return Ok(Vec::new());
    };
    let page_addr = vsdx_vsd::page_id(a.container, a.page_dup);
    let mut changed = Vec::new();
    for shapes in node.elements_seq() {
        if shapes.local() != vsdx_vsd::ELEM_SHAPES {
            continue;
        }
        for c in shapes.elements_seq() {
            if c.local() != vsdx_vsd::ELEM_SHAPE || vsdx_vsd::deleted(c) {
                continue;
            }
            let Ok(id) = gostd::strconv::parse_uint(c.attr("ID").as_deref().unwrap_or(""), 10, 32)
            else {
                continue;
            };
            let child = vsdx_vsd::shape_id(&page_addr, id as u32, 1);
            let cshape = text_shape_of(c);
            let mut cells = Vec::new();
            // names are the cells written; settled adds the bound
            // cells of a written axis whose value read shows already,
            // which recompute_shape_fixed takes as given: not
            // dependents of the written ones it cannot evaluate, and
            // not changed, so what depends only on them (a Geometry
            // Y of Height*0, its input value stale) is left alone.
            let (mut names, mut settled) = (Vec::new(), Vec::new());
            for &name in GROUP_SCALE_CELLS {
                let Some((cell, origin)) =
                    st.res.cell(Some(&cshape), &vsdx_sheet::shape_cell(name))
                else {
                    continue;
                };
                if origin != vsdx_inherit::LOCAL {
                    continue;
                }
                let Some((side, k)) = group_scale_formula(&cell.f, a.shape) else {
                    continue;
                };
                if !axes.has(&side) {
                    continue;
                }
                let v = if side == vsdx_vsd::CELL_HEIGHT {
                    gh * k
                } else {
                    gw * k
                };
                settled.push(name.to_string());
                if shown_inches(v, &cell.v) {
                    continue;
                }
                cells.push(vsdx_edit::EditCell {
                    n: name.to_string(),
                    v: vsdx_vsd::format_inches(v),
                    u: cell.u.into_owned(),
                    f: cell.f.into_owned(),
                    ..Default::default()
                });
                names.push(name.to_string());
            }
            if cells.is_empty() {
                continue;
            }
            ws.set_cells(&child, &cells)
                .or_else(|e| move_edit_error(&e))?;
            let stale = ws
                .recompute_shape_fixed(&child, &names, &settled)
                .or_else(|e| move_edit_error(&e).map(|()| Vec::new()))?;
            if !stale.is_empty() {
                formula_refusal(
                    &child,
                    field,
                    &stale_formulas(&st, Some(&cshape), &child, &stale),
                )?;
            }
            changed.push(child.clone());
            if is_group(c) {
                let wrote = |name: &str| names.iter().any(|n| n == name);
                let sub = ScaleAxes {
                    width: wrote(vsdx_vsd::CELL_WIDTH),
                    height: wrote(vsdx_vsd::CELL_HEIGHT),
                };
                changed.extend(scale_group(ws, &child, sub, field, depth + 1)?);
            }
        }
    }
    Ok(changed)
}

/// staleFormulas returns the cells of RecomputeShape's stale list for
/// the child at addr (entries "<addr> <cell>") with their effective
/// formulas as st's resolver gives them ("" when none is found).
pub(crate) fn stale_formulas(
    st: &StyleShape,
    cshape: Option<&vsdx_inherit::Shape>,
    addr: &str,
    stale: &[String],
) -> Vec<FormulaCell> {
    let prefix = format!("{addr} ");
    stale
        .iter()
        .map(|entry| {
            let name = entry.strip_prefix(&prefix).unwrap_or(entry);
            let cell = vsdx_edit::ref_key(name).and_then(|key| st.res.cell(cshape, &key));
            FormulaCell {
                name: name.to_string(),
                formula: cell.map(|(c, _)| c.f).unwrap_or_default().into_owned(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each side reads its own axis.
    #[test]
    fn scale_axes_by_side() {
        let a = ScaleAxes {
            width: true,
            height: false,
        };
        assert!(a.has("Width") && !a.has("Height"));
        let a = ScaleAxes {
            width: false,
            height: true,
        };
        assert!(!a.has("Width") && a.has("Height"));
    }
}
