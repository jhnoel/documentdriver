use crate::*;
use gostd::strconv::parse_uint;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;
use vsdx_edit::{Settlement, WrittenCell};
use vsdx_vsd as vsd;

/// placeForms are the shape-level cells of an object's place, and of
/// its text block's, compared in the form read shows them: lengths in
/// points, angles in degrees, flips as booleans. A cell of these the
/// plan made is removed by SettleCells when the shape shows its value
/// without it.
pub(crate) static PLACE_FORMS: LazyLock<std::collections::BTreeMap<&'static str, CellForm>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("Angle", CellForm::Degrees),
            ("BeginX", CellForm::Points),
            ("BeginY", CellForm::Points),
            ("EndX", CellForm::Points),
            ("EndY", CellForm::Points),
            ("FlipX", CellForm::Bool),
            ("FlipY", CellForm::Bool),
            ("Height", CellForm::Points),
            ("ImgHeight", CellForm::Points),
            ("ImgOffsetX", CellForm::Points),
            ("ImgOffsetY", CellForm::Points),
            ("ImgWidth", CellForm::Points),
            ("LocPinX", CellForm::Points),
            ("LocPinY", CellForm::Points),
            ("PinX", CellForm::Points),
            ("PinY", CellForm::Points),
            ("TxtAngle", CellForm::Degrees),
            ("TxtHeight", CellForm::Points),
            ("TxtLocPinX", CellForm::Points),
            ("TxtLocPinY", CellForm::Points),
            ("TxtPinX", CellForm::Points),
            ("TxtPinY", CellForm::Points),
            ("TxtWidth", CellForm::Points),
            ("Width", CellForm::Points),
        ])
    });

/// placeSections are the sections whose cells are lengths a place
/// write recomputes (Geometry rows, control handles, connection
/// points): compared in points. Control handles are stored as section
/// Control, where text_block writes its TextPosition row.
pub(crate) static PLACE_SECTIONS: LazyLock<std::collections::BTreeMap<&'static str, bool>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("Connection", true),
            ("Control", true),
            ("Geometry", true),
        ])
    });

/// SettleCells settles, after the plan's last operation, the cells the
/// plan wrote (edit.Workspace.SettleCells, rulings A5, D8 and D9):
///
///   - a cell of the input whose value read shows as the input's, and
///     whose formula is the input's (or none or the inherited marker,
///     where the input's is on the allow list: settleFormulaKept; or
///     none, where the input's binds it to its unchanged group:
///     groupBoundIntact), gets the input's own V, U and F back;
///   - when read shows a 2-D shape where the input placed it (placeBack:
///     box, rot and flips from its place cells), each of its place cells
///     (placeCells; textCells and the Control row the text pins read
///     when its text block's box is the input's too) gets the input's
///     bytes back, or is removed when the plan made
///     it, though a box sent back in read's rounding left it in other
///     digits;
///   - on such a shape, a value a place write recomputed (a place or
///     text-block cell or a Geometry, Control or Connection cell with the
///     input's formula, or one the plan made with none or F="Inh")
///     follows: it goes back too unless another cell of the shape is
///     kept;
///   - a place cell the plan made, holding no formula of its own, is
///     removed when the shape shows the same value without it (its
///     master's, then its style chain's);
///   - a style cell the plan made with the value the shape shows
///     without it (markInherits writes a field with any other value
///     whole) follows: it goes once no other cell of the shape is kept,
///     the rest of its field being the input's again.
///
/// A page sheet's cells are only restored.
/// inches is whether the plan's units are inches: a length then reads
/// the same only at every digit read shows in inches (shownLength).
pub fn settle_cells(
    ws: &vsdx_edit::Workspace,
    inches: bool,
) -> std::result::Result<(), gostd::Error> {
    let r = vsdx_inherit::new(&ws.doc());
    let mut shapes: HashMap<Option<Node>, Rc<vsdx_inherit::Shape>> = HashMap::new();
    let places: RefCell<HashMap<Option<Node>, PlaceVerdict>> = RefCell::default();
    let groups: RefCell<GroupPlaces> = RefCell::default();
    let verdict = |c: &WrittenCell| -> PlaceVerdict {
        if let Some(v) = places.borrow().get(&c.sheet) {
            return *v;
        }
        let v = place_back(ws, &r, &mut groups.borrow_mut(), &c.part, c.sheet, inches);
        places.borrow_mut().insert(c.sheet, v);
        v
    };
    // place_is_back: the shape is where the input placed it, so a value
    // a place write recomputed may follow its cells back (it stays
    // when another cell of the shape is kept, as a text block moved
    // on purpose keeps its own).
    let place_is_back = |c: &WrittenCell| -> bool {
        let v = verdict(c);
        if text_control(&c.key) {
            // A control row a connector's text pins read follows only
            // when the text block is back too.
            return v.shape && v.text;
        }
        v.shape
    };
    // place_cell_back: the cell is a place cell of a shape read shows
    // where the input placed it (a text cell needs the text block
    // back as well); or a cell of the control row a connector's text
    // pins read, once the text block is back (text_block writes it
    // with the pins, so it goes back with them).
    let place_cell_back = |c: &WrittenCell| -> bool {
        if text_control(&c.key) {
            let v = verdict(c);
            return v.shape && v.text;
        }
        if !c.key.section.is_empty() {
            return false;
        }
        if PLACE_CELLS.contains_key(&*c.key.cell) {
            return verdict(c).shape;
        }
        let v = verdict(c);
        TEXT_CELLS.contains_key(&*c.key.cell) && v.shape && v.text
    };
    let mut judged = None;
    ws.settle_cells(&mut |c| {
        // The sheet judged before this one is settled by now: its cells may
        // have changed.
        if judged != c.sheet {
            if let Some(group) = judged {
                groups.borrow_mut().remove(&group);
            }
            judged = c.sheet;
        }
        if c.page_sheet {
            if !c.made
                && c.had_v
                && settle_formula_kept(&c.f, &c.orig_f)
                && shown_same(&r, &c.key, &c.orig_v, &c.v, inches)
            {
                return Settlement::Restore;
            }
            return Settlement::Keep;
        }
        if !c.made {
            let kept = settle_formula_kept(&c.f, &c.orig_f)
                || (c.f.is_empty()
                    && c.sheet
                        .is_some_and(|el| group_bound_intact(ws, el, &c.orig_f)));
            if c.had_v && kept && shown_same(&r, &c.key, &c.orig_v, &c.v, inches) {
                return Settlement::Restore;
            }
            if c.had_v && kept && place_cell_back(c) {
                return Settlement::Restore;
            }
            if !c.f.is_empty() && c.f == c.orig_f && place_dependent(&c.key) && place_is_back(c) {
                return Settlement::Follow;
            }
            return Settlement::Keep;
        }
        let style = settle_style_cell(c);
        if !settle_droppable(c) && !style {
            return Settlement::Keep;
        }
        let shape = shapes.entry(c.sheet).or_insert_with(|| {
            let shape = text_shape_of(c.sheet);
            shape.page.replace(page_shape_of(&r, &c.part));
            shape
        });
        let inherited = shown_without(&r, Some(shape), &c.key)
            .is_some_and(|shown| shown_same(&r, &c.key, &shown, &c.v, inches));
        if style {
            // A cell mark_inherits wrote to keep a field whole goes
            // once the rest of the shape is back to the input's.
            return if inherited {
                Settlement::Follow
            } else {
                Settlement::Keep
            };
        }
        if inherited {
            return Settlement::Drop;
        }
        if place_is_back(c) {
            return if place_cell_back(c) {
                Settlement::Drop
            } else {
                Settlement::Follow
            };
        }
        Settlement::Keep
    })
}

/// shownWithout returns the value read would show for the cell at key
/// of shape s without that cell of its own: the effective value from
/// its master shape or style chain, a theme value included
/// (inherit.Resolver.Effective), evaluated with the rest of s's own
/// sheet in place, since a theme value depends on the shape's own theme
/// index and quick style cells. It reports false when no sheet on that
/// chain stores the cell or its themed value is not derived.
pub(crate) fn shown_without(
    r: &vsdx_inherit::Resolver,
    s: Option<&vsdx_inherit::Shape>,
    key: &vsdx_sheet::Key,
) -> Option<String> {
    let s = s?;
    let without = s.clone();
    let sheet = s.sheet.borrow().clone();
    without
        .sheet
        .replace(sheet.and_then(|sheet| sheet.without(key)));
    let (cell, _, ok, _) = r.effective(Some(&without), key);
    (ok && cell.v != vsd::VALUE_THEMED).then_some(cell.v.into_owned())
}

/// pageShapeOf returns the page sheet of the page stored in part, for a
/// theme index cell that stores 65534 (inherit.Shape.Page), and None
/// when no page of the document is stored there or it has no page sheet.
pub(crate) fn page_shape_of(
    r: &vsdx_inherit::Resolver,
    part: &str,
) -> Option<Rc<vsdx_inherit::Shape>> {
    let key = opc::part_key(part);
    let pages = r.doc()?.pages.borrow().clone();
    let sheet = pages
        .iter()
        .filter(|e| opc::part_key(&e.part) == key)
        .find_map(|e| e.page_sheet)?;
    Some(vsdx_inherit::page_shape(sheet))
}

/// settleStyleCell reports whether c is a shape-level style cell
/// (inheritForms, not a place cell) holding no formula of its own or the
/// inherited marker: one markInherits writes with the rest of its field.
pub(crate) fn settle_style_cell(c: &vsdx_edit::WrittenCell) -> bool {
    if !c.key.section.is_empty() || (!c.f.is_empty() && c.f != vsd::FORMULA_INHERITED) {
        return false;
    }
    let cell = &*c.key.cell;
    INHERIT_FORMS.contains_key(cell) && !PLACE_FORMS.contains_key(cell)
}

/// placeCells are the shape-level cells of a 2-D shape's place, which
/// read shows together as box, rot, flip_h and flip_v (placeBack).
pub(crate) static PLACE_CELLS: LazyLock<std::collections::BTreeMap<&'static str, bool>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("Angle", true),
            ("FlipX", true),
            ("FlipY", true),
            ("Height", true),
            ("LocPinX", true),
            ("LocPinY", true),
            ("PinX", true),
            ("PinY", true),
            ("Width", true),
        ])
    });

/// textCells are the shape-level cells of a text block's place, which
/// read shows together as text_block's box and angle (placeBack).
pub(crate) static TEXT_CELLS: LazyLock<std::collections::BTreeMap<&'static str, bool>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("TxtAngle", true),
            ("TxtHeight", true),
            ("TxtLocPinX", true),
            ("TxtLocPinY", true),
            ("TxtPinX", true),
            ("TxtPinY", true),
            ("TxtWidth", true),
        ])
    });

/// textControl reports whether key is a cell of a control handle's row,
/// which a Dynamic connector's TxtPinX and TxtPinY read (text_block
/// writes its TextPosition row).
pub(crate) fn text_control(key: &vsdx_sheet::Key) -> bool {
    key.section == CONTROL_SECTION
}

/// placeDependent reports whether key names a cell a place write
/// recomputes from the cells it writes (edit.RecomputeShape): a
/// shape-level place or text-block cell (placeForms) or a cell of a
/// place section (placeSections).
pub(crate) fn place_dependent(key: &vsdx_sheet::Key) -> bool {
    if key.section.is_empty() {
        return PLACE_FORMS.contains_key(&*key.cell);
    }
    PLACE_SECTIONS.contains_key(&*key.section)
}

/// settleFormulaKept reports whether a cell's formula f, after the
/// plan, lets a restore put the input's orig back: the same formula,
/// or none or the inherited marker where the input's is on the allow
/// list (the F="Inh" a write dropped, a constant). An input formula
/// outside it (a group member's Sheet.<group>!Width*k that
/// object.ungroup or a box replaced by its value) is not brought back.
pub(crate) fn settle_formula_kept(f: &str, orig: &str) -> bool {
    f == orig || (vsdx_formula::allowed(orig) && (f.is_empty() || f == vsd::FORMULA_INHERITED))
}

/// groupBoundIntact reports whether the input formula orig of a cell
/// of shape el, which a write replaced by its value, may come back: it
/// binds the cell to the size of the group el is still in
/// (Sheet.<group>!Width*k or Height*k, groupScaleFormula), and the
/// plan left that group's Width or Height cell as the input had it.
pub(crate) fn group_bound_intact(ws: &vsdx_edit::Workspace, el: Node, orig: &str) -> bool {
    let Some(shapes) = el.parent().filter(|p| p.local() == vsd::ELEM_SHAPES) else {
        return false;
    };
    let Some(g) = shapes.parent().filter(|p| p.local() == vsd::ELEM_SHAPE) else {
        return false;
    };
    let Some(id) = g.attr("ID") else { return false };
    let Ok(gid) = parse_uint(&id, 10, 32) else {
        return false;
    };
    let Some((side, _)) = group_scale_formula(orig, gid as u32) else {
        return false;
    };
    match g
        .elements_seq()
        .find(|c| c.local() == vsd::ELEM_CELL && c.attr("N").unwrap_or_default() == side)
    {
        Some(c) => !c.modified() && !ws.core().created(c),
        None => true,
    }
}

/// settleDroppable reports whether a cell the plan made may be removed:
/// a place cell (placeDependent) with no formula or the inherited
/// marker.
pub(crate) fn settle_droppable(c: &vsdx_edit::WrittenCell) -> bool {
    (c.f.is_empty() || c.f == vsd::FORMULA_INHERITED) && place_dependent(&c.key)
}

/// shownSame reports whether the stored values a and b of the cell key
/// read the same: in the form read shows the field the cell belongs to
/// (inheritForms and placeForms for a shape-level cell, points for a
/// place section's), else as the same text or the same number.
pub(crate) fn shown_same(
    r: &vsdx_inherit::Resolver,
    key: &vsdx_sheet::Key,
    a: &str,
    b: &str,
    inches: bool,
) -> bool {
    if a == b {
        return true;
    }
    let form = if key.section.is_empty() {
        // PLACE_FORMS first: Angle is a plain number to mark_inherits
        // but read shows it in degrees.
        PLACE_FORMS
            .get(&*key.cell)
            .or_else(|| INHERIT_FORMS.get(&*key.cell))
            .copied()
    } else {
        PLACE_SECTIONS
            .contains_key(&*key.section)
            .then_some(CellForm::Points)
    };
    match form {
        Some(CellForm::Color) => {
            let color = |v: &str| r.doc().and_then(|d| d.color(v));
            return color(a).is_some_and(|x| color(b).is_some_and(|y| x == y));
        }
        Some(CellForm::TextBg) => {
            return vsd::text_background(a)
                .is_some_and(|x| vsd::text_background(b).is_some_and(|y| x == y));
        }
        Some(CellForm::Bool) => {
            return vsd::bool(a).is_some_and(|x| vsd::bool(b).is_some_and(|y| x == y));
        }
        _ => {}
    }
    let (Some(x), Some(y)) = (vsd::number(a), vsd::number(b)) else {
        return false;
    };
    form.map_or(x == y, |form| same_in_form(form, x, y, inches))
}

/// sameInForm reports whether the numbers x and y read the same in
/// form: points (in the plan's units: inches at full precision
/// when inches) and percent to read's two decimals, degrees as read
/// shows an angle, anything else as the same number.
pub(crate) fn same_in_form(form: CellForm, x: f64, y: f64, inches: bool) -> bool {
    match form {
        CellForm::Points => vsd::show_inches(x, inches) == vsd::show_inches(y, inches),
        CellForm::Percent => geom::format_num(x * 100.0) == geom::format_num(y * 100.0),
        CellForm::Degrees => geom::format_num(vsd::degrees(x)) == geom::format_num(vsd::degrees(y)),
        _ => x == y,
    }
}
