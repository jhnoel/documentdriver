use crate::*;

/// maxPlace is the largest magnitude a placement may have: a plan
/// number (box, pin, from, to, dx, dy in the plan's units) or a cell a
/// move writes (inches). Visio's own limit is not known; this bound is
/// what read can show: a length at it stays finite in points
/// (1e300 in is 7.2e301 pt) and in the sums and products that place a
/// shape, while a stored PinX of 1E+307 in overflows to +Inf pt (hunt
/// finding 5). Far beyond any real drawing.
pub(crate) const MAX_PLACE: f64 = 1e+300;

/// placeable reports whether v is a number within maxPlace.
pub(crate) fn placeable(v: &[f64]) -> bool {
    v.iter().all(|x| !x.is_nan() && x.abs() <= MAX_PLACE)
}

/// checkPlaceRange is the extra rule that every placement number of
/// object.add (box, pin, from, to), object.set (box, from, to),
/// object.move and object.duplicate (dx, dy) is within maxPlace.
pub(crate) fn check_place_range(s: &dyn Spec) -> Option<(String, String)> {
    let fields: Vec<(&str, &[f64])> = if let Some(v) = spec_as::<ObjectAddSpec>(s) {
        vec![
            ("box", v.box_.as_deref().unwrap_or_default()),
            ("pin", v.pin.as_deref().unwrap_or_default()),
            ("from", v.from.as_deref().unwrap_or_default()),
            ("to", v.to.as_deref().unwrap_or_default()),
        ]
    } else if let Some(v) = spec_as::<ObjectSetSpec>(s) {
        vec![
            ("box", v.box_.as_deref().unwrap_or_default()),
            ("from", v.from.as_deref().unwrap_or_default()),
            ("to", v.to.as_deref().unwrap_or_default()),
        ]
    } else if let Some(v) = spec_as::<ObjectMoveSpec>(s) {
        vec![
            ("dx", std::slice::from_ref(&v.dx)),
            ("dy", std::slice::from_ref(&v.dy)),
        ]
    } else {
        let v = spec_as::<ObjectDuplicateSpec>(s)?;
        vec![
            ("dx", std::slice::from_ref(&v.dx)),
            ("dy", std::slice::from_ref(&v.dy)),
        ]
    };
    let (name, _) = fields.into_iter().find(|f| !placeable(f.1))?;
    broken(
        &format!("{name} is beyond the range a drawing can hold (at most 1e300 in magnitude)"),
        name,
    )
}

/// moveField is the plan field a moved cell answers to: dy for a y
/// cell (PinY, BeginY, EndY), dx for every other.
pub(crate) fn move_field(cell: &str) -> &'static str {
    match cell {
        vsdx_vsd::CELL_PIN_Y | vsdx_vsd::CELL_BEGIN_Y | vsdx_vsd::CELL_END_Y => "dy",
        _ => "dx",
    }
}

/// placeRefusal is the refusal of a write that would place shapeAddr
/// beyond maxPlace: invalid_operation at field.
pub(crate) fn place_refusal(shape_addr: &str, field: &str) -> gostd::Result<()> {
    Err(cli::err!(cli::CODE_INVALID_OPERATION, field, "{shape_addr} would be placed beyond the range a drawing can hold (at most 1e300 in from the origin)").into())
}
