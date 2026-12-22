use crate::*;
use std::sync::LazyLock;

/// cellForm is how a cell object.set writes is compared with the value
/// the shape inherits: in the form read shows the field it belongs to.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub(crate) enum CellForm {
    #[default]
    Number = 0,
    Color = 1,
    Points = 2,
    Percent = 3,
    Bool = 4,
    TextBg = 5,
    Degrees = 6,
}

/// inheritForms lists the cells of object.set's fill, line, shadow,
/// text_block (valign, margins, background), rot and flips that
/// markInherits compares with the inherited value. Line ends are marked
/// by lineEndCells (an absent arrow is none).
pub(crate) static INHERIT_FORMS: LazyLock<std::collections::BTreeMap<&'static str, CellForm>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("Angle", CellForm::Number),
            ("BottomMargin", CellForm::Points),
            ("FillBkgnd", CellForm::Color),
            ("FillBkgndTrans", CellForm::Number),
            ("FillForegnd", CellForm::Color),
            ("FillPattern", CellForm::Number),
            ("FlipX", CellForm::Bool),
            ("FlipY", CellForm::Bool),
            ("LeftMargin", CellForm::Points),
            ("LineColor", CellForm::Color),
            ("LinePattern", CellForm::Number),
            ("LineWeight", CellForm::Points),
            ("RightMargin", CellForm::Points),
            ("ShapeShdwOffsetX", CellForm::Points),
            ("ShapeShdwOffsetY", CellForm::Points),
            ("ShapeShdwType", CellForm::Number),
            ("ShdwForegnd", CellForm::Color),
            ("ShdwForegndTrans", CellForm::Percent),
            ("ShdwPattern", CellForm::Number),
            ("TextBkgnd", CellForm::TextBg),
            ("TextBkgndTrans", CellForm::Percent),
            ("TopMargin", CellForm::Points),
            ("VerticalAlign", CellForm::Number),
        ])
    });

/// absentZero lists the cells whose absence (no sheet on the chain
/// stores one) object.set and read take as 0, as their comparisons do:
/// no shadow (shadowCells), an opaque text background (setTextBlock)
/// and an opaque fill background (styleFillMatches).
pub(crate) static ABSENT_ZERO: LazyLock<std::collections::BTreeMap<&'static str, bool>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("FillBkgndTrans", true),
            ("ShdwPattern", true),
            ("TextBkgndTrans", true),
        ])
    });

/// markInherits returns the cells of one field (fill, line, shadow, a
/// text_block member, the transform) with each cell named in
/// inheritForms whose value equals, in its form, the one st shows
/// without a cell of its own (its master's, then its style chain's)
/// marked Inherits, so a cell of that name an earlier op of the plan
/// made is removed. When every such cell of the field is marked, the
/// field's value is the inherited one and a cell the shape lacks is
/// left out rather than made (a line shown again after "none" removes
/// the pattern cell the plan made and adds no colour or weight); a
/// field with any other value is written whole, so its origin becomes
/// local. A cell the input stored is written as before. A value the
/// inherited cell does not give (absent, except the absentZero cells;
/// themed; not a number or colour) is not marked.
pub(crate) fn mark_inherits(
    st: &StyleShape,
    cells: &[vsdx_edit::EditCell],
) -> Vec<vsdx_edit::EditCell> {
    let mut cells = cells.to_vec();
    if st.shape.is_none() {
        return cells;
    }
    let inh = style_inherited_shape(st);
    let mut all = true;
    for c in cells.iter_mut().filter(|c| !c.drop) {
        let Some(&form) = INHERIT_FORMS.get(c.n.as_str()) else {
            continue;
        };
        c.inherits = c.inherits || inherited_equals(&inh, form, &c.n, &c.v);
        all = all && c.inherits;
    }
    if all {
        cells.retain(|c| !c.inherits || style_own_cell(st, &c.n));
    }
    cells
}

/// styleOwnCell reports whether st's own sheet (as the plan has left
/// it) stores cell name.
pub(crate) fn style_own_cell(st: &StyleShape, name: &str) -> bool {
    let sheet = st.shape.as_ref().and_then(|s| s.sheet.borrow().clone());
    sheet.is_some_and(|s| s.cell(&vsdx_sheet::shape_cell(name.to_string())).is_some())
}

/// inheritedEquals reports whether cell name of inh (a shape without
/// its own sheet) shows the stored value v in form.
pub(crate) fn inherited_equals(inh: &StyleShape, form: CellForm, name: &str, v: &str) -> bool {
    match form {
        CellForm::Color => {
            let got = style_color_cell(inh, name);
            return got.is_some() && got == vsdx_vsd::color(v);
        }
        CellForm::TextBg => {
            let (Some(got), Some((none, hex, index))) =
                (text_bg_of(inh), vsdx_vsd::text_background(v))
            else {
                return false;
            };
            return index < 0 && got.none == none && got.hex == hex;
        }
        CellForm::Bool => {
            let got = style_stored_cell(inh, name).and_then(|got| vsdx_vsd::bool(&got));
            return got.is_some() && got == vsdx_vsd::bool(v);
        }
        _ => {}
    }
    let got = if ABSENT_ZERO.contains_key(name) && style_stored_cell(inh, name).is_none() {
        Some(0.0)
    } else {
        style_number_cell(inh, name)
    };
    let (Some(got), Some(want)) = (got, vsdx_vsd::number(v)) else {
        return false;
    };
    match form {
        CellForm::Points => {
            vsdx_vsd::show_inches(got, inh.in_.get()) == vsdx_vsd::show_inches(want, inh.in_.get())
        }
        CellForm::Percent => geom::format_num(got * 100.0) == geom::format_num(want * 100.0),
        _ => got == want,
    }
}

/// dropCells returns a Drop cell for each name: a cell of that name the
/// plan made is removed, and nothing else is written.
pub(crate) fn drop_cells(names: &[&str]) -> Vec<vsdx_edit::EditCell> {
    names
        .iter()
        .map(|&n| vsdx_edit::EditCell {
            n: n.to_string(),
            drop: true,
            ..Default::default()
        })
        .collect()
}
