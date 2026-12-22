use crate::*;
use gostd::strconv;
use std::collections::BTreeMap;
use std::rc::Rc;

/// minGroupInches is the smallest side a new group is given (a group of
/// shapes that all lie on one line would otherwise have no width or
/// height to scale its children by).
pub(crate) const MIN_GROUP_INCHES: f64 = 0.01;

/// groupMember is one shape group.create wraps: its address, its loaded
/// sheet and its transform in the container's space.
#[derive(Clone)]
pub(crate) struct GroupMember {
    pub(crate) addr: String,
    pub(crate) st: Rc<StyleShape>,
    pub(crate) one_d: bool,
}

impl GroupCreateSpec {
    /// Run implements group.create: it wraps the shapes at At (resolved
    /// through aliases), all of one container, in a new group, as Visio's
    /// Group command writes one: a Shape of Type Group with LineStyle,
    /// FillStyle and TextStyle 3, its PinX and PinY at the centre of the
    /// shapes' bounding box in the container (the corners of each 2-D
    /// shape's box and each 1-D shape's ends), Width and Height that box's
    /// size (at least minGroupInches), LocPinX Width*0.5 and LocPinY
    /// Height*0.5, no rotation or flip, ResizeMode 0, no geometry. The
    /// group stands where the frontmost shape stood; the shapes move into
    /// it in paint order and keep their IDs. Each shape's place is
    /// rewritten into the group's space: a 2-D shape's PinX, PinY, Width
    /// and Height, a 1-D shape's BeginX, BeginY, EndX and EndY, with
    /// Visio's formulas Sheet.<group>!Width*k and Sheet.<group>!Height*k
    /// (so resizing the group scales them, in Visio and in object.set),
    /// except a cell whose formula vsdx does not evaluate (a glued end, a
    /// connector's (BeginX+EndX)/2 pin), whose value is moved and formula
    /// kept. Changed: the group, then the shapes. The alias names the
    /// group.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let mut addrs: Vec<String> = Vec::new();
        for (i, raw) in self.at.iter().enumerate() {
            let field = format!("at[{i}]");
            let addr = resolve_alias(raw, aliases, &field)?;
            target_refusal(ws, &addr, &field, true)?;
            inherited_sub_shape_refusal(ws, &addr, &field)?;
            addrs.push(addr);
        }
        let d = ws.doc();
        let addr0 = addrs.first().map(String::as_str).unwrap_or("");
        if d.kind.get() == vsdx_doc::STENCIL {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{addr0} is in a stencil: stencils cannot be edited"
            )
            .into());
        }
        let Ok(first) = vsdx_vsd::parse(addr0) else {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at[0]",
                "{addr0} is not a shape address"
            )
            .into());
        };
        let page_addr = vsdx_vsd::page_id(first.container, first.page_dup);
        let r = vsdx_inherit::new(&d);
        scaled_refusal(
            &r,
            Some(&d),
            first.container,
            first.page_dup,
            &page_addr,
            "at",
        )?;
        let pg = add_load_page(ws, &r, first.container, first.page_dup)?;
        let wanted: BTreeMap<String, bool> = addrs.iter().map(|a| (a.clone(), true)).collect();
        let located = add_locate(ws, &pg, &page_addr, &wanted, &r);
        let mut members: Vec<GroupMember> = Vec::new();
        let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
        let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (i, addr) in addrs.iter().enumerate() {
            let field = format!("at[{i}]");
            let a = match vsdx_vsd::parse(addr) {
                Ok(a) if a.container == first.container && a.page_dup == first.page_dup => a,
                _ => {
                    return Err(cli::err!(
                        cli::CODE_OPERATION_FAILED,
                        field,
                        "{addr} is not on {page_addr}: group shapes of one container"
                    )
                    .into());
                }
            };
            let Some(loc) = located.get(addr) else {
                return Err(cli::err!(cli::CODE_NOT_FOUND, field, "no {addr}: not found").into());
            };
            if !loc.ok {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    field,
                    "{addr}: its transform is not derived, so it cannot be grouped"
                )
                .into());
            }
            let st = load_shape_sheet(ws, &a, addr)?;
            let one_d = style_number_cell(&st, vsdx_vsd::CELL_BEGIN_X).is_some();
            members.push(GroupMember {
                addr: addr.clone(),
                st,
                one_d,
            });
            let t = &loc.t;
            let local = t.local();
            for (x, y) in [
                (0.0, 0.0),
                (t.width, 0.0),
                (t.width, t.height),
                (0.0, t.height),
            ] {
                let p = local.apply(geom::Pt { x, y });
                (x0, y0) = (least(x0, p.x), least(y0, p.y));
                (x1, y1) = (greatest(x1, p.x), greatest(y1, p.y));
            }
        }
        if x1 - x0 < MIN_GROUP_INCHES {
            let mid = (x0 + x1) / 2.0;
            (x0, x1) = (mid - MIN_GROUP_INCHES / 2.0, mid + MIN_GROUP_INCHES / 2.0);
        }
        if y1 - y0 < MIN_GROUP_INCHES {
            let mid = (y0 + y1) / 2.0;
            (y0, y1) = (mid - MIN_GROUP_INCHES / 2.0, mid + MIN_GROUP_INCHES / 2.0);
        }
        let (w, h) = (x1 - x0, y1 - y0);
        let gid = ws
            .next_shape_id(&page_addr)
            .or_else(|e| id_space_error(&e, &page_addr).and(Err(e)))?;
        let inches = vsdx_vsd::format_inches;
        let (pin_x, pin_y) = (inches(x0 + w / 2.0), inches(y0 + h / 2.0));
        let (loc_x, loc_y) = (inches(w / 2.0), inches(h / 2.0));
        let corner = group_origin(
            &vsdx_place::Transform::default(),
            &pin_x,
            &pin_y,
            &loc_x,
            &loc_y,
        );
        let frag = group_fragment(
            self.name.as_ref(),
            &pin_x,
            &pin_y,
            &inches(w),
            &inches(h),
            &loc_x,
            &loc_y,
        );
        let group = ws.group_shapes(&addrs, &frag).map_err(|e| {
            let code = if e.is(&vsdx_edit::err_not_found()) {
                cli::CODE_NOT_FOUND
            } else {
                cli::CODE_OPERATION_FAILED
            };
            cli::err!(code, "at", "{e}")
        })?;
        if !vsdx_vsd::parse(&group).is_ok_and(|ga| ga.shape == gid) {
            return Err(cli::err!(
                cli::CODE_INTERNAL,
                "",
                "group.create: the group is {group}, want ID {gid}"
            )
            .into());
        }
        let mut changed = vec![group.clone()];
        let sheet_ref = format!("Sheet.{gid}!");
        for m in &members {
            let cells = group_member_cells(m, x0, y0, w, h, &sheet_ref, corner.as_ref());
            ws.set_cells(&m.addr, &cells)
                .or_else(|e| move_edit_error(&e))?;
            changed.push(m.addr.clone());
        }
        Ok((group, changed, Vec::new(), String::new()))
    }
}

/// least returns the smaller of a and b, NaN when either is NaN.
fn least(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        gostd::math::min(a, b)
    }
}

/// greatest returns the larger of a and b, NaN when either is NaN.
fn greatest(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        gostd::math::max(a, b)
    }
}

/// groupFragment is the new group's Shape element, without its ID:
/// Visio's cells for a group whose centre is (pinX, pinY) in its
/// container, w by h inches, with LocPin (locX, locY), all stored
/// values, and an empty Shapes.
pub(crate) fn group_fragment(
    name: Option<&String>,
    pin_x: &str,
    pin_y: &str,
    w: &str,
    h: &str,
    loc_x: &str,
    loc_y: &str,
) -> Vec<u8> {
    let mut b = String::from("<Shape");
    if let Some(name) = name.filter(|n| !n.is_empty()) {
        let n = ooxml_xmlscan::escape_attr(name, b'\'');
        b.push_str(&format!(" NameU='{n}' Name='{n}'"));
    }
    b.push_str(&format!(
        " Type='{}' LineStyle='3' FillStyle='3' TextStyle='3'>",
        vsdx_vsd::SHAPE_TYPE_GROUP
    ));
    let cells = [
        (vsdx_vsd::CELL_PIN_X, pin_x, ""),
        (vsdx_vsd::CELL_PIN_Y, pin_y, ""),
        (vsdx_vsd::CELL_WIDTH, w, ""),
        (vsdx_vsd::CELL_HEIGHT, h, ""),
        (vsdx_vsd::CELL_LOC_PIN_X, loc_x, "Width*0.5"),
        (vsdx_vsd::CELL_LOC_PIN_Y, loc_y, "Height*0.5"),
        (vsdx_vsd::CELL_ANGLE, "0", ""),
        (vsdx_vsd::CELL_FLIP_X, "0", ""),
        (vsdx_vsd::CELL_FLIP_Y, "0", ""),
        ("ResizeMode", "0", ""),
    ];
    for (n, v, f) in cells {
        b.push_str(&format!("<Cell N='{n}' V='{v}'"));
        if !f.is_empty() {
            b.push_str(&format!(" F='{f}'"));
        }
        b.push_str("/>");
    }
    b.push_str("<Shapes/></Shape>");
    b.into_bytes()
}

/// groupMemberCells returns the cells that put member m in the group
/// whose lower-left corner is (x0, y0) in the container and whose size
/// is w by h inches (sheetRef "Sheet.<id>!"): each place cell moved by
/// the corner, with Visio's Sheet.<id>!Width*k or Height*k formula
/// where the cell's formula is a constant (or none), else its value
/// moved and its formula kept (an inherited one as F="Inh"). With
/// corner, the group's exact lower-left corner as stored decimals
/// (groupOrigin), a moved cell is its stored value minus the corner in
/// exact decimal arithmetic and an unmoved one keeps its stored value,
/// so ungrouping gives the stored values back byte for byte; a value
/// that is not a plain decimal falls back to floats.
pub(crate) fn group_member_cells(
    m: &GroupMember,
    x0: f64,
    y0: f64,
    w: f64,
    h: f64,
    sheet_ref: &str,
    corner: Option<&[String; 2]>,
) -> Vec<vsdx_edit::EditCell> {
    // Each cell's name, the shift of its value, its axis in corner (None:
    // not moved), and the group's side and size it scales with.
    let places: &[(&str, f64, Option<usize>, &str, f64)] = if m.one_d {
        &[
            (vsdx_vsd::CELL_BEGIN_X, x0, Some(0), "Width", w),
            (vsdx_vsd::CELL_BEGIN_Y, y0, Some(1), "Height", h),
            (vsdx_vsd::CELL_END_X, x0, Some(0), "Width", w),
            (vsdx_vsd::CELL_END_Y, y0, Some(1), "Height", h),
            (vsdx_vsd::CELL_PIN_X, x0, Some(0), "", 0.0),
            (vsdx_vsd::CELL_PIN_Y, y0, Some(1), "", 0.0),
        ]
    } else {
        &[
            (vsdx_vsd::CELL_PIN_X, x0, Some(0), "Width", w),
            (vsdx_vsd::CELL_PIN_Y, y0, Some(1), "Height", h),
            (vsdx_vsd::CELL_WIDTH, 0.0, None, "Width", w),
            (vsdx_vsd::CELL_HEIGHT, 0.0, None, "Height", h),
        ]
    };
    let mut cells = Vec::new();
    for &(name, shift, axis, side, size) in places {
        let Some(v) = style_number_cell(&m.st, name) else {
            continue;
        };
        let nv = v - shift;
        let exact = corner.and_then(|corner| {
            let sv = style_stored_cell(&m.st, name)?;
            match axis {
                Some(axis) => exact_shift(&sv, "0", &corner[axis]),
                None => plain_decimal(&sv).then_some(sv),
            }
        });
        let stored = exact.unwrap_or_else(|| vsdx_vsd::format_inches(nv));
        let (f, origin) = text_cell_formula(&m.st, name);
        let constant = f.is_empty() || vsdx_formula::allowed(&f);
        let formula = if !side.is_empty() && constant && size > 0.0 {
            format!(
                "{sheet_ref}{side}*{}",
                strconv::format_float(nv / size, 'g', 12, 64)
            )
        } else if constant {
            String::new()
        } else if origin == vsdx_inherit::LOCAL {
            f
        } else {
            vsdx_vsd::FORMULA_INHERITED.to_string()
        };
        cells.push(vsdx_edit::EditCell {
            n: name.to_string(),
            v: stored,
            u: stored_unit(&m.st, name).unwrap_or_default(),
            f: formula,
            ..Default::default()
        });
    }
    cells
}

/// storedUnit returns the U of the effective cell name of st, when it
/// has one.
pub(crate) fn stored_unit(st: &StyleShape, name: &str) -> Option<String> {
    let (c, _) = st.res.cell(
        st.shape.as_deref(),
        &vsdx_sheet::shape_cell(name.to_string()),
    )?;
    (!c.u.is_empty()).then_some(c.u.into_owned())
}

/// groupScaleFormula parses Visio's group-relative formula
/// Sheet.<id>!Width*k or Sheet.<id>!Height*k (spaces and case as Visio
/// reads them): the side ("Width" or "Height") and k, for a group of
/// stored ID id.
pub(crate) fn group_scale_formula(f: &str, id: u32) -> Option<(String, f64)> {
    let s = ascii::lower(&f.replace(' ', ""));
    let rest = s.strip_prefix(&format!("sheet.{id}!"))?;
    for (lower, side) in [
        ("width*", vsdx_vsd::CELL_WIDTH),
        ("height*", vsdx_vsd::CELL_HEIGHT),
    ] {
        if let Some(num) = rest.strip_prefix(lower) {
            let k = strconv::parse_float(num, 64)
                .ok()
                .filter(|k| k.is_finite())?;
            return Some((side.to_string(), k));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The unnamed group's element, byte for byte.
    #[test]
    fn writes_the_group_fragment() {
        let got = group_fragment(None, "3", "4.5", "2", "1", "1", "0.5");
        let want = "<Shape Type='Group' LineStyle='3' FillStyle='3' TextStyle='3'>\
            <Cell N='PinX' V='3'/><Cell N='PinY' V='4.5'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/>\
            <Cell N='LocPinX' V='1' F='Width*0.5'/><Cell N='LocPinY' V='0.5' F='Height*0.5'/>\
            <Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Cell N='ResizeMode' V='0'/>\
            <Shapes/></Shape>";
        assert_eq!(String::from_utf8(got).unwrap(), want);
    }

    /// A NaN corner is kept, whatever it is compared with.
    #[test]
    fn bounds_keep_nan() {
        assert!(least(f64::NEG_INFINITY, f64::NAN).is_nan());
        assert!(greatest(f64::NAN, f64::INFINITY).is_nan());
        assert_eq!((least(1.0, -2.0), greatest(1.0, -2.0)), (-2.0, 1.0));
    }
}
