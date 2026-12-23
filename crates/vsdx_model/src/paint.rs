use crate::*;
use std::rc::Rc;
use vsdx_inherit::{Origin, Resolver, Shape};
use vsdx_sheet::{Key, SheetCell};

/// paint derives fill and line: FillPattern 0 is fill "none", otherwise
/// FillForegnd through doc.Document.Color; LinePattern 0 is line "none",
/// otherwise LineWeight in points, LineColor through Color and
/// LinePattern as Dash. Every cell is read through
/// inherit.Resolver.Effective, so a Themed cell shows its theme value
/// (origin theme); a Themed cell whose theme value is not derived, and
/// unresolvable colours, omit with the reason. Chunk M2b, MF3; theme
/// values, task vsdx-theme.
pub(crate) fn paint(o: &Object, r: &Resolver, s: &Shape) {
    use vsdx_vsd::{CELL_FILL_FOREGND, CELL_FILL_PATTERN};
    use vsdx_vsd::{CELL_LINE_COLOR, CELL_LINE_PATTERN, CELL_LINE_WEIGHT};
    let fill = [CELL_FILL_PATTERN, CELL_FILL_FOREGND];
    if !unpainted(o, r, s, &fill, vsdx_vsd::CELL_GEOM_NO_FILL) {
        paint_fill(o, r, s);
    }
    let line = [CELL_LINE_PATTERN, CELL_LINE_WEIGHT, CELL_LINE_COLOR];
    if !unpainted(o, r, s, &line, vsdx_vsd::CELL_GEOM_NO_LINE) {
        paint_line(o, r, s);
    }
    let open_path = {
        let geom = o.geom.borrow();
        (*geom == vsdx_path::POLYLINE || *geom == vsdx_path::CURVE)
            && !o.closed.get()
            && o.paths.borrow().is_none()
    };
    if o.kind == CONNECTOR || open_path {
        paint_line_ends(o, r, s);
    }
    if o.kind == SHAPE || o.kind == GROUP {
        paint_shadow(o, r, s);
    }
}

/// unpainted reports whether s, a connector or a group, has a fill (or a
/// line) in name only: its style or theme holds the cells, neither it nor
/// its master does, and no Geometry section of it is drawn with one, as off,
/// NoFill or NoLine, says. Read then shows none.
fn unpainted(o: &Object, r: &Resolver, s: &Shape, cells: &[&'static str], off: &str) -> bool {
    use vsdx_inherit::{STYLE, THEME};
    if o.kind != CONNECTOR && o.kind != GROUP {
        return false;
    }
    let own = |name: &&'static str| {
        effective(r, s, name).is_some_and(|(_, origin, _)| origin != STYLE && origin != THEME)
    };
    if cells.iter().any(own) {
        return false;
    }
    let on = |section_ix: i64, cell: &str| {
        let key = Key {
            section: vsdx_vsd::SECTION_GEOMETRY.into(),
            section_ix,
            row_ix: -1,
            cell: cell.to_string().into(),
            ..Key::default()
        };
        r.cell(Some(s), &key)
            .is_some_and(|(c, _)| formats_is_on(&c.v))
    };
    let mut seen = None;
    !r.rows(Some(s), vsdx_vsd::SECTION_GEOMETRY)
        .iter()
        .map(|row| row.key.section_ix)
        .any(|ix| {
            seen.replace(ix) != Some(ix) && !on(ix, off) && !on(ix, vsdx_vsd::CELL_GEOM_NO_SHOW)
        })
}

/// effective returns the effective shape-level cell name of s with its
/// origin and the reason a Themed value was not derived, None when no
/// sheet stores it.
fn effective(r: &Resolver, s: &Shape, name: &'static str) -> Option<(SheetCell, Origin, String)> {
    let (c, origin, ok, why) = r.effective(Some(s), &vsdx_sheet::shape_cell(name));
    ok.then_some((c, origin, why))
}

/// paintFill sets o's fill from the effective FillPattern and
/// FillForegnd cells of s: a pattern of 0 is fill none, otherwise the
/// foreground colour through paintColor, and a pattern from 2 to 24
/// also its name and background (paintBackground). A Themed pattern
/// whose theme value is not derived (checked before the pattern is
/// parsed as a number), such a themed or
/// unresolvable foreground, or a pattern that is not a number, leaves
/// the fill out with an omission; a foreground no sheet stores leaves
/// it out silently when no pattern is stored either. A gradient
/// (FillPattern 25 to 40) or a number MS-VSDX does not define is not
/// shown either (fillUnshown): its omission gives that reason, and
/// when the foreground is derived the fill is kept for the view, marked
/// Unshown, with no origin. The fill's origin is the most inherited of
/// the pattern and foreground cells' origins.
pub(crate) fn paint_fill(o: &Object, r: &Resolver, s: &Shape) {
    let mut pattern_n = 1.0;
    let mut unshown = String::new();
    let mut pattern_origin = Origin::default();
    let pattern = effective(r, s, vsdx_vsd::CELL_FILL_PATTERN);
    let pattern_ok = pattern.is_some();
    if let Some((pattern, origin, why)) = pattern {
        if pattern.v == vsdx_vsd::VALUE_THEMED {
            omit(o, "fill", why);
            return;
        }
        let Some(n) = vsdx_vsd::number(&pattern.v) else {
            omit(
                o,
                "fill",
                format!("{} not a number", vsdx_vsd::CELL_FILL_PATTERN),
            );
            return;
        };
        if n == 0.0 {
            o.fill.replace(Some(Rc::new(Paint {
                none: true,
                ..Paint::default()
            })));
            set_origin(o, "fill", origin);
            return;
        }
        pattern_n = n;
        pattern_origin = origin;
        unshown = fill_unshown(n, &pattern.v);
    }
    // left_out records why the fill is left out: the pattern's reason when
    // read shows no fill of that pattern at all, else why.
    let left_out = |why: String| {
        omit(
            o,
            "fill",
            if unshown.is_empty() {
                why
            } else {
                unshown.clone()
            },
        )
    };
    let Some((fore, fore_origin, fore_why)) = effective(r, s, vsdx_vsd::CELL_FILL_FOREGND) else {
        if pattern_ok {
            left_out(format!("{} not stored", vsdx_vsd::CELL_FILL_FOREGND));
        }
        return;
    };
    if fore.v == vsdx_vsd::VALUE_THEMED {
        left_out(fore_why);
        return;
    }
    let Some(hex) = paint_color(r, &fore.v) else {
        left_out(format!("colour {} not resolved", fore.v));
        return;
    };
    let fill = Rc::new(Paint {
        hex,
        ..Paint::default()
    });
    o.fill.replace(Some(fill.clone()));
    if !unshown.is_empty() {
        fill.unshown.set(true);
        omit(o, "fill", unshown);
        return;
    }
    let mut best = box_origin(&[pattern_origin, fore_origin]);
    let (min, max) = (
        vsdx_vsd::FILL_PATTERN_MIN as f64,
        vsdx_vsd::FILL_PATTERN_MAX as f64,
    );
    if pattern_n >= min && pattern_n <= max && pattern_n == pattern_n.trunc() {
        let key = vsdx_vsd::format_inches(pattern_n);
        let name = vsdx_vsd::FILL_PATTERN_NAMES
            .get(key.as_str())
            .map(|name| name.to_string());
        fill.pattern.replace(name.unwrap_or(key));
        best = box_origin(&[best, paint_background(o, &fill, r, s)]);
    }
    set_origin(o, "fill", best);
}

/// fillUnshown returns why read does not show a fill of the non-zero
/// FillPattern n (stored as v), or "" when it shows one: a gradient
/// (vsd.FillGradientMin to vsd.FillGradientMax), whose stops are not
/// read, is "gradient fill not derived" (ruling D10: a gradient is not
/// its foreground colour); a number MS-VSDX does not define (not a whole
/// number from 1 to vsd.FillGradientMax) is "FillPattern <v> not
/// derived".
pub(crate) fn fill_unshown(n: f64, v: &str) -> String {
    if n != n.trunc() || n < 1.0 || n > vsdx_vsd::FILL_GRADIENT_MAX as f64 {
        return format!("{} {v} not derived", vsdx_vsd::CELL_FILL_PATTERN);
    }
    if n >= vsdx_vsd::FILL_GRADIENT_MIN as f64 {
        return "gradient fill not derived".into();
    }
    String::new()
}

/// paintBackground sets the background of o's pattern fill from the
/// effective FillBkgndTrans and FillBkgnd cells: a transparency of 1
/// (fully clear) is BgNone; otherwise the background colour through
/// paintColor, left out with a fill.bg omission when it is themed,
/// unresolvable or not stored, and noted as fill.bg when a partial
/// transparency is not shown. It returns the origin of the cells used.
pub(crate) fn paint_background(o: &Object, fill: &Paint, r: &Resolver, s: &Shape) -> Origin {
    let mut best = Origin::default();
    let mut trans = 0.0;
    if let Some((t, origin)) = r.cell(
        Some(s),
        &vsdx_sheet::shape_cell(vsdx_vsd::CELL_FILL_BKGND_TRANS),
    ) {
        let Some(v) = vsdx_vsd::number(&t.v) else {
            omit(
                o,
                "fill.bg",
                shadow_reason(&t.v, &themed_why(r, s, vsdx_vsd::CELL_FILL_BKGND_TRANS)),
            );
            return best;
        };
        trans = v;
        best = origin;
    }
    if trans >= 1.0 {
        fill.bg_none.set(true);
        return best;
    }
    let Some((bg, origin, why)) = effective(r, s, vsdx_vsd::CELL_FILL_BKGND) else {
        omit(
            o,
            "fill.bg",
            format!("{} not stored", vsdx_vsd::CELL_FILL_BKGND),
        );
        return best;
    };
    let hex = paint_color(r, &bg.v).filter(|_| bg.v != vsdx_vsd::VALUE_THEMED);
    let Some(hex) = hex else {
        omit(o, "fill.bg", shadow_reason(&bg.v, &why));
        return best;
    };
    fill.bg_hex.replace(hex);
    if trans > 0.0 {
        let shown = vsdx_vsd::format_inches(trans);
        omit(
            o,
            "fill.bg",
            format!("{} {shown} not shown", vsdx_vsd::CELL_FILL_BKGND_TRANS),
        );
    }
    box_origin(&[best, origin])
}

/// paintLine sets o's line from the effective LinePattern, LineWeight
/// and LineColor cells of s: a pattern of 0 is line none, otherwise the
/// weight in points (stored inches through vsd.PointsPerInch), the
/// colour through paintColor and the pattern as stored for Dash. A
/// Themed pattern whose theme value is not derived (checked before the
/// pattern is parsed as a number) leaves the whole line out; such a
/// Themed weight (checked before it is parsed as a number) or such a
/// themed or unresolvable colour omits only
/// that part, keeping the rest; a cell that is not a number omits that
/// part. A line no sheet stores at all is left out. The line's origin
/// is the most inherited of the origins of the parts it shows.
pub(crate) fn paint_line(o: &Object, r: &Resolver, s: &Shape) {
    let pattern = effective(r, s, vsdx_vsd::CELL_LINE_PATTERN);
    if let Some((pattern, origin, why)) = &pattern {
        if pattern.v == vsdx_vsd::VALUE_THEMED {
            omit(o, "line", why.as_str());
            return;
        }
        let Some(n) = vsdx_vsd::number(&pattern.v) else {
            omit(
                o,
                "line",
                format!("{} not a number", vsdx_vsd::CELL_LINE_PATTERN),
            );
            return;
        };
        if n == 0.0 {
            o.line.replace(Some(Rc::new(Line {
                none: true,
                ..Line::default()
            })));
            set_origin(o, "line", origin);
            return;
        }
    }
    let weight = effective(r, s, vsdx_vsd::CELL_LINE_WEIGHT);
    let color = effective(r, s, vsdx_vsd::CELL_LINE_COLOR);
    if pattern.is_none() && weight.is_none() && color.is_none() {
        return;
    }
    let mut line = Line::default();
    let mut best = Origin::default();
    if let Some((weight, origin, why)) = weight {
        if weight.v == vsdx_vsd::VALUE_THEMED {
            omit(o, "line", why);
        } else if let Some(n) = vsdx_vsd::number(&weight.v) {
            line.w = n * PPI;
            line.has_w = true;
            best = box_origin(&[best, origin]);
        } else {
            omit(
                o,
                "line",
                format!("{} not a number", vsdx_vsd::CELL_LINE_WEIGHT),
            );
        }
    }
    if let Some((color, origin, why)) = color {
        if color.v == vsdx_vsd::VALUE_THEMED {
            omit(o, "line", why);
        } else if let Some(hex) = paint_color(r, &color.v) {
            line.color = hex;
            best = box_origin(&[best, origin]);
        } else {
            omit(o, "line", format!("colour {} not resolved", color.v));
        }
    }
    if let Some((pattern, origin, _)) = pattern {
        line.dash = pattern.v.into_owned();
        best = box_origin(&[best, origin]);
    }
    o.line.replace(Some(Rc::new(line)));
    if !best.is_empty() {
        set_origin(o, "line", best);
    }
}

/// paintColor resolves a stored colour value v for resolver r through
/// the document's colour table (Resolver.Doc().Color), so a stored hex
/// is normalised, a document or built-in index is resolved, and
/// "Themed" and an index no table holds report false. A nil resolver
/// resolves only a stored hex.
pub(crate) fn paint_color(r: &Resolver, v: &str) -> Option<String> {
    match r.doc() {
        Some(d) => d.color(v),
        None => vsdx_doc::Document::default().color(v),
    }
}

/// paintLineEnds sets a connector's line ends (docs/contract.md §8):
/// for each of Begin and End, the effective arrow cell, shown only when
/// it is not 0; a themed arrow omits line.begin or line.end, a themed
/// size omits only line.begin.size or line.end.size. A line that is
/// none shows no ends. The ends share the line's origin key.
pub(crate) fn paint_line_ends(o: &Object, r: &Resolver, s: &Shape) {
    if o.line.borrow().as_deref().is_some_and(|l| l.none) {
        return;
    }
    for (begin, prop, arrow, size) in [
        (
            true,
            "line.begin",
            vsdx_vsd::CELL_BEGIN_ARROW,
            vsdx_vsd::CELL_BEGIN_ARROW_SIZE,
        ),
        (
            false,
            "line.end",
            vsdx_vsd::CELL_END_ARROW,
            vsdx_vsd::CELL_END_ARROW_SIZE,
        ),
    ] {
        let Some((cell, mut best, why)) = effective(r, s, arrow) else {
            continue;
        };
        if cell.v == vsdx_vsd::VALUE_THEMED {
            omit(o, prop, why);
            continue;
        }
        let Some(n) = vsdx_vsd::number(&cell.v) else {
            omit(o, prop, format!("{arrow} not a number"));
            continue;
        };
        if n == 0.0 {
            continue;
        }
        let key = vsdx_vsd::format_inches(n);
        let name = vsdx_vsd::ARROW_NAMES
            .get(key.as_str())
            .map(|name| name.to_string());
        let mut end = LineEnd {
            arrow: name.unwrap_or(key),
            ..LineEnd::default()
        };
        if let Some((sz, origin, why)) = effective(r, s, size) {
            if sz.v == vsdx_vsd::VALUE_THEMED {
                omit(o, format!("{prop}.size"), why);
            } else if let Some(v) = vsdx_vsd::number(&sz.v) {
                end.size = v;
                end.has_size = true;
                best = box_origin(&[best, origin]);
            }
        }
        let line = o.line.borrow_mut().get_or_insert_default().clone();
        if begin { &line.begin } else { &line.end }.replace(Some(Rc::new(end)));
        let have = o.origins.borrow().get("line").cloned().unwrap_or_default();
        set_origin(o, "line", box_origin(&[have, best]));
    }
}

/// paintShadow sets a shape's or group's shadow (docs/contract.md §8)
/// from the effective ShdwPattern: 0 or absent is no shadow; themed or
/// not a number omits shadow; otherwise colour (ShdwForegnd),
/// transparency (ShdwForegndTrans as percent) and, when ShapeShdwType
/// is 1, the offset (ShapeShdwOffsetX/Y, inches y up, shown in points
/// y down), each omitted alone when themed or not derived. A non-zero
/// blur, oblique angle or scale is named in omitted.
pub(crate) fn paint_shadow(o: &Object, r: &Resolver, s: &Shape) {
    let Some((pattern, mut best, why)) = effective(r, s, vsdx_vsd::CELL_SHDW_PATTERN) else {
        return;
    };
    if pattern.v == vsdx_vsd::VALUE_THEMED {
        omit(o, "shadow", why);
        return;
    }
    let Some(n) = vsdx_vsd::number(&pattern.v) else {
        omit(
            o,
            "shadow",
            format!("{} not a number", vsdx_vsd::CELL_SHDW_PATTERN),
        );
        return;
    };
    if n == 0.0 {
        return;
    }
    let cell = |name| r.cell(Some(s), &vsdx_sheet::shape_cell(name));
    let mut sh = Shadow::default();
    if let Some((c, origin, why)) = effective(r, s, vsdx_vsd::CELL_SHDW_FOREGND) {
        match paint_color(r, &c.v).filter(|_| c.v != vsdx_vsd::VALUE_THEMED) {
            Some(hex) => {
                sh.color = hex;
                sh.has_color = true;
                best = box_origin(&[best, origin]);
            }
            None => omit(o, "shadow.color", shadow_reason(&c.v, &why)),
        }
    }
    if let Some((t, origin)) = cell(vsdx_vsd::CELL_SHDW_FOREGND_TRANS) {
        match vsdx_vsd::scaled(&t.v, 100.0) {
            Some(v) => {
                sh.transparency = v;
                sh.has_trans = true;
                best = box_origin(&[best, origin]);
            }
            None => {
                let why = themed_why(r, s, vsdx_vsd::CELL_SHDW_FOREGND_TRANS);
                omit(o, "shadow.transparency", shadow_reason(&t.v, &why));
            }
        }
    }
    let number = |name| cell(name).and_then(|(c, origin)| Some((vsdx_vsd::number(&c.v)?, origin)));
    if number(vsdx_vsd::CELL_SHAPE_SHDW_TYPE).is_some_and(|(n, _)| n == 1.0) {
        let offset = (
            number(vsdx_vsd::CELL_SHAPE_SHDW_OFFSET_X),
            number(vsdx_vsd::CELL_SHAPE_SHDW_OFFSET_Y),
        );
        if let (Some((x, xo)), Some((y, yo))) = offset {
            sh.offset = [x * PPI, -y * PPI];
            sh.has_offset = true;
            best = box_origin(&[best, xo, yo]);
        } else {
            omit(o, "shadow.offset", "themed value not derived");
        }
    } else {
        omit(o, "shadow.offset", "page default shadow not derived");
    }
    for (name, plain) in [
        (vsdx_vsd::CELL_SHAPE_SHDW_BLUR, 0.0),
        (vsdx_vsd::CELL_SHAPE_SHDW_OBLIQUE, 0.0),
        (vsdx_vsd::CELL_SHAPE_SHDW_SCALE, 1.0),
    ] {
        if let Some((v, _)) = cell(name)
            && vsdx_vsd::number(&v.v).is_some_and(|f| f != plain)
        {
            omit(o, "shadow", format!("{name} {} not shown", v.v));
        }
    }
    o.shadow.replace(Some(Rc::new(sh)));
    set_origin(o, "shadow", best);
}

/// shadowReason is the omission reason of a shadow or fill background
/// member stored as v: why, the reason Effective gave, for a Themed
/// value (inherit.ThemedNotDerived when why is empty), otherwise the
/// value not derived.
pub(crate) fn shadow_reason(v: &str, why: &str) -> String {
    if v != vsdx_vsd::VALUE_THEMED {
        return format!("value {v} not derived");
    }
    if why.is_empty() {
        vsdx_inherit::THEMED_NOT_DERIVED
    } else {
        why
    }
    .to_string()
}

/// themedWhy returns the reason Effective gives for cell name of s, ""
/// when it is not a Themed cell left out.
pub(crate) fn themed_why(r: &Resolver, s: &Shape, name: &'static str) -> String {
    r.effective(Some(s), &vsdx_sheet::shape_cell(name)).3
}
