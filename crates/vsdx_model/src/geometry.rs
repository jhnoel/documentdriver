use crate::*;
use geom::Pt;
use std::rc::Rc;
use vsdx_inherit::{Origin, Resolver, Shape};
use vsdx_place::{Frame, Transform};
use vsdx_sheet::Key;

/// PPI is vsd.PointsPerInch as a float.
pub(crate) const PPI: f64 = vsdx_vsd::POINTS_PER_INCH as f64;

/// geometry derives the box (2-D, and 1-D with Full), the ends (1-D) and
/// the sites (with Sites or Full) from the effective transform cells and
/// Connection rows, through place.Box, place.Point and place.Site, and
/// sets the box and ends origins. A cell that is absent or not a number
/// omits the property with its reason. Chunk M2a.
pub(crate) fn geometry(
    o: &Object,
    r: &Resolver,
    s: &Shape,
    t: &ShapeTransform,
    f: Frame,
    page_h: f64,
    opt: &Options,
) {
    let one_d = o.kind == CONNECTOR
        || r.cell(Some(s), &vsdx_sheet::shape_cell(vsdx_vsd::CELL_BEGIN_X))
            .is_some();
    if one_d {
        for (prop, end, x, y) in [
            (
                "from",
                &o.from,
                vsdx_vsd::CELL_BEGIN_X,
                vsdx_vsd::CELL_BEGIN_Y,
            ),
            ("to", &o.to, vsdx_vsd::CELL_END_X, vsdx_vsd::CELL_END_Y),
        ] {
            match end_point(r, s, f, page_h, x, y) {
                Err(reason) => omit(o, prop, reason),
                Ok((pt, origin)) => {
                    end.replace(Some(Rc::new(pt)));
                    set_origin(o, prop, origin);
                }
            }
        }
    }
    if !one_d || opt.full {
        match t {
            Err(missing) => omit(o, "box", missing_reason(r, s, missing)),
            Ok(t) => match vsdx_place::box_(f, t, page_h) {
                Err(err) => omit(o, "box", err.to_string()),
                Ok(b) => {
                    o.box_.replace(Some(Rc::new(b)));
                    set_origin(o, "box", transform_origin(r, s));
                }
            },
        }
    }
    if let Ok(t) = t
        && (opt.sites || opt.full)
    {
        o.sites.replace(sites_of(r, s, f, t, page_h));
    }
}

/// ShapeTransform is what transform_of reads of a shape: the walk reads it
/// once and hands it on.
pub(crate) type ShapeTransform = Result<Transform, &'static str>;

/// transformOf reads a shape's effective transform cells; ok is false
/// (with the missing or unreadable cell named) when one cannot be
/// derived. Chunk M2a.
pub(crate) fn transform_of(r: &Resolver, s: &Shape) -> ShapeTransform {
    let num = |name| shape_number(r, s, name).ok_or(name);
    let flag = |name| bool_cell(r, s, name).map_err(|_| name);
    Ok(Transform {
        pin_x: num(vsdx_vsd::CELL_PIN_X)?,
        pin_y: num(vsdx_vsd::CELL_PIN_Y)?,
        width: num(vsdx_vsd::CELL_WIDTH)?,
        height: num(vsdx_vsd::CELL_HEIGHT)?,
        loc_pin_x: num(vsdx_vsd::CELL_LOC_PIN_X)?,
        loc_pin_y: num(vsdx_vsd::CELL_LOC_PIN_Y)?,
        angle: num(vsdx_vsd::CELL_ANGLE)?,
        flip_x: flag(vsdx_vsd::CELL_FLIP_X)?,
        flip_y: flag(vsdx_vsd::CELL_FLIP_Y)?,
    })
}

/// numCell reads the effective number of the shape-level cell name for s;
/// reason is "" on success, otherwise the omission reason naming the cell
/// ("PinX not stored" when no sheet stores it, "PinX not a number" when
/// the stored V does not parse).
pub(crate) fn num_cell(
    r: &Resolver,
    s: &Shape,
    name: &'static str,
) -> Result<(f64, Origin), String> {
    let Some((cell, origin)) = r.cell(Some(s), &vsdx_sheet::shape_cell(name)) else {
        return Err(format!("{name} not stored"));
    };
    match vsdx_vsd::number(&cell.v) {
        Some(v) => Ok((v, origin)),
        None => Err(format!("{name} not a number")),
    }
}

/// boolCell reads the effective boolean of the shape-level cell name for s;
/// reason is "" on success, otherwise the omission reason naming the cell.
pub(crate) fn bool_cell(r: &Resolver, s: &Shape, name: &'static str) -> Result<bool, String> {
    let Some((cell, _)) = r.cell(Some(s), &vsdx_sheet::shape_cell(name)) else {
        return Err(format!("{name} not stored"));
    };
    vsdx_vsd::bool(&cell.v).ok_or_else(|| format!("{name} not a boolean"))
}

/// missingReason returns the omission reason for the transform cell named
/// missing, which transformOf already found unreadable.
pub(crate) fn missing_reason(r: &Resolver, s: &Shape, missing: &'static str) -> String {
    let reason = if missing == vsdx_vsd::CELL_FLIP_X || missing == vsdx_vsd::CELL_FLIP_Y {
        bool_cell(r, s, missing).err()
    } else {
        num_cell(r, s, missing).err()
    };
    reason.unwrap_or_else(|| format!("{missing} not stored"))
}

/// endPoint returns the view point of the 1-D end whose coordinates are
/// the shape-level cells xName and yName in f's space, with the most
/// inherited of their origins; reason is non-empty (naming the first
/// missing or unreadable coordinate) when the end cannot be derived.
pub(crate) fn end_point(
    r: &Resolver,
    s: &Shape,
    f: Frame,
    page_h: f64,
    x_name: &'static str,
    y_name: &'static str,
) -> Result<(Pt, Origin), String> {
    let (x, ox) = num_cell(r, s, x_name)?;
    let (y, oy) = num_cell(r, s, y_name)?;
    Ok((vsdx_place::point(f, x, y, page_h), box_origin(&[ox, oy])))
}

/// sitesOf returns the connection sites of s in row order: for each
/// effective Connection row the point of its X and Y cells through
/// place.Site, numbered by row IX+1; rows whose X or Y cannot be read
/// are left out.
pub(crate) fn sites_of(r: &Resolver, s: &Shape, f: Frame, t: &Transform, page_h: f64) -> Vec<Site> {
    let mut sites = Vec::new();
    for row in r.rows(Some(s), vsdx_vsd::SECTION_CONNECTION) {
        if row.key.row_ix < 0 {
            continue;
        }
        if let (Some(x), Some(y)) = (
            row_number(r, s, &row.key, "X"),
            row_number(r, s, &row.key, "Y"),
        ) {
            sites.push(Site {
                n: row.key.row_ix.wrapping_add(1),
                pt: vsdx_place::site(f, t, x, y, page_h),
            });
        }
    }
    sites
}

/// siteAt returns the connection site of s numbered n (the n of
/// Connections.Xn, row IX + 1) in f's space, and false when there is
/// no such row or its X or Y cannot be read. It is sitesOf for the one
/// site, so a caller that needs only one site (the glue pass) builds no
/// site list.
pub(crate) fn site_at(
    r: &Resolver,
    s: &Shape,
    f: Frame,
    t: &Transform,
    page_h: f64,
    n: i64,
) -> Option<Pt> {
    let rows = r.rows(Some(s), vsdx_vsd::SECTION_CONNECTION);
    let row = rows
        .iter()
        .find(|row| row.key.row_ix.wrapping_add(1) == n)?;
    let x = row_number(r, s, &row.key, "X")?;
    let y = row_number(r, s, &row.key, "Y")?;
    Some(vsdx_place::site(f, t, x, y, page_h))
}

/// rowNumber reads the effective number of cell cellName of the row
/// named by key for s, reporting false when it is absent or not a number.
pub(crate) fn row_number(
    r: &Resolver,
    s: &Shape,
    key: &Key,
    cell_name: &'static str,
) -> Option<f64> {
    let (cell, _) = r.cell(Some(s), &key.with_cell(cell_name))?;
    vsdx_vsd::number(&cell.v)
}

/// transformOrigin returns the most inherited origin of the transform
/// cells of s, as box's origin. It folds the cells' origins one at a
/// time (boxOrigin is the maximum over its arguments, so a fold equals
/// the fold of the whole list), rather than building the list first.
pub(crate) fn transform_origin(r: &Resolver, s: &Shape) -> Origin {
    let mut best = Origin::default();
    for name in [
        vsdx_vsd::CELL_PIN_X,
        vsdx_vsd::CELL_PIN_Y,
        vsdx_vsd::CELL_WIDTH,
        vsdx_vsd::CELL_HEIGHT,
        vsdx_vsd::CELL_LOC_PIN_X,
        vsdx_vsd::CELL_LOC_PIN_Y,
        vsdx_vsd::CELL_ANGLE,
        vsdx_vsd::CELL_FLIP_X,
        vsdx_vsd::CELL_FLIP_Y,
    ] {
        if let Some((_, origin)) = r.cell(Some(s), &vsdx_sheet::shape_cell(name)) {
            best = box_origin(&[best, origin]);
        }
    }
    best
}

/// setOrigin records origin for prop on o, creating the origins map when
/// o has none. The map is sized for the properties one object can hold
/// (from, to, box, fill, line, html), so its first insert builds one
/// bucket array instead of growing by rehashing.
pub(crate) fn set_origin(o: &Object, prop: &str, origin: &'static str) {
    Rc::make_mut(&mut o.origins.borrow_mut()).insert(prop.into(), origin);
}
