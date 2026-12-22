use crate::*;
use gostd::bail;
use gostd::fmt::{V, q};
use ooxml_xmlscan::escape_attr;
use std::fmt::Write;
use vsdx_vsd::format_inches;

/// Shape is a new master-less 2-D shape: its ID, optional name, kind
/// ("rect" or "ellipse"), stored transform (inches, radians), fill and
/// line ("" keeps the style's) and the style IDs (3, Normal, as the
/// corpus's master-less shapes use).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub id: u32,
    pub name: String,
    pub geom: String,
    pub pin_x: f64,
    pub pin_y: f64,
    pub width: f64,
    pub height: f64,
    pub loc_pin_x: f64,
    pub loc_pin_y: f64,
    pub angle: f64,
    pub flip_x: bool,
    pub flip_y: bool,
    pub fill_hex: String,
    pub line_hex: String,
    /// inches; 0 keeps the style's
    pub line_weight: f64,
    pub style: u32,
    /// Points and Closed are a polyline's or curve's path in relative
    /// units (fractions of Width and Height, y up), without the closing
    /// repeat; unused by rect and ellipse.
    pub points: Vec<geom::Pt>,
    pub closed: bool,
    /// Paths, when set, are a polyline's or curve's several paths, one
    /// Geometry section each (IX 0, 1, ...), in place of Points and
    /// Closed.
    pub paths: Vec<vsdx_path::Subpath>,
}

/// ShapeXML returns the Shape element. For a polyline or curve it is
/// the transform, fill and line cells and the path's Geometry section
/// (writePathGeometry), with no Connection section. Otherwise it is:
/// transform cells (LocPinX and
/// LocPinY with formulas Width*k, Height*k and their values), fill and
/// line cells when set, a Connection section of four points (X1 top
/// centre, X2 right middle, X3 bottom centre, X4 left middle, with
/// Width*/Height* formulas), and one Geometry section: rect as
/// RelMoveTo (0,0), RelLineTo (1,0) (1,1) (0,1) (0,0), ellipse as one
/// Ellipse row (centre W/2,H/2, A,B the right point, C,D the top point,
/// with formulas). Numbers through vsd.FormatInches. Chunk K3.
/// It refuses a non-finite PinX, PinY, Width, Height, LocPinX, LocPinY,
/// Angle or LineWeight, and a negative LineWeight, naming the field;
/// a zero LineWeight keeps the style's. Chunk K3F.
pub fn shape_xml(s: &Shape) -> std::result::Result<Vec<u8>, gostd::Error> {
    let is_path = s.geom == vsdx_path::POLYLINE || s.geom == vsdx_path::CURVE;
    if s.geom != vsdx_path::RECT && s.geom != vsdx_path::ELLIPSE && !is_path {
        bail!(
            "vsdx: emit ShapeXML: unknown geom {} (want rect, ellipse, polyline or curve)",
            q(&s.geom)
        );
    }
    let mut paths: Vec<(&[geom::Pt], bool)> = s
        .paths
        .iter()
        .map(|p| (p.points.as_slice(), p.closed))
        .collect();
    if is_path {
        if paths.is_empty() {
            paths.push((&s.points, s.closed));
        }
        for (points, closed) in &paths {
            check_path(points, *closed)?;
        }
    }
    for (name, v) in [
        ("PinX", s.pin_x),
        ("PinY", s.pin_y),
        ("Width", s.width),
        ("Height", s.height),
        ("LocPinX", s.loc_pin_x),
        ("LocPinY", s.loc_pin_y),
        ("Angle", s.angle),
        ("LineWeight", s.line_weight),
    ] {
        if !v.is_finite() {
            bail!("vsdx: emit ShapeXML: {name} {} is not finite", V(v));
        }
    }
    if s.line_weight < 0.0 {
        bail!(
            "vsdx: emit ShapeXML: LineWeight {} is negative",
            V(s.line_weight)
        );
    }
    for (name, v) in [("Width", s.width), ("Height", s.height)] {
        if v <= 0.0 {
            bail!("vsdx: emit ShapeXML: {name} must be positive, got {}", V(v));
        }
    }
    let mut b = String::with_capacity(1024);
    let _ = write!(b, "<Shape ID='{}'", s.id);
    if !s.name.is_empty() {
        let name = escape_attr(&s.name, b'\'');
        let _ = write!(b, " NameU='{name}' Name='{name}'");
    }
    b.push_str(" Type='Shape'");
    if s.style != 0 {
        let style = s.style;
        let _ = write!(
            b,
            " LineStyle='{style}' FillStyle='{style}' TextStyle='{style}'"
        );
    }
    b.push('>');
    write_cell(&mut b, vsdx_vsd::CELL_PIN_X, &format_inches(s.pin_x));
    write_cell(&mut b, vsdx_vsd::CELL_PIN_Y, &format_inches(s.pin_y));
    write_cell(&mut b, vsdx_vsd::CELL_WIDTH, &format_inches(s.width));
    write_cell(&mut b, vsdx_vsd::CELL_HEIGHT, &format_inches(s.height));
    let loc_x = format!("Width*{}", format_inches(s.loc_pin_x / s.width));
    write_formula_cell(
        &mut b,
        vsdx_vsd::CELL_LOC_PIN_X,
        &format_inches(s.loc_pin_x),
        &loc_x,
    );
    let loc_y = format!("Height*{}", format_inches(s.loc_pin_y / s.height));
    write_formula_cell(
        &mut b,
        vsdx_vsd::CELL_LOC_PIN_Y,
        &format_inches(s.loc_pin_y),
        &loc_y,
    );
    write_cell(&mut b, vsdx_vsd::CELL_ANGLE, &format_inches(s.angle));
    write_cell(&mut b, vsdx_vsd::CELL_FLIP_X, flip_bool(s.flip_x));
    write_cell(&mut b, vsdx_vsd::CELL_FLIP_Y, flip_bool(s.flip_y));
    if !s.fill_hex.is_empty() {
        write_cell(
            &mut b,
            vsdx_vsd::CELL_FILL_FOREGND,
            &escape_attr(&s.fill_hex, b'\''),
        );
        write_cell(&mut b, vsdx_vsd::CELL_FILL_PATTERN, ONE);
    }
    if !s.line_hex.is_empty() {
        write_cell(
            &mut b,
            vsdx_vsd::CELL_LINE_COLOR,
            &escape_attr(&s.line_hex, b'\''),
        );
    }
    if s.line_weight != 0.0 {
        write_cell(
            &mut b,
            vsdx_vsd::CELL_LINE_WEIGHT,
            &format_inches(s.line_weight),
        );
    }
    if is_path {
        for (ix, (points, closed)) in paths.iter().enumerate() {
            write_path_geometry(&mut b, &s.geom, points, *closed, ix as i64);
        }
        b.push_str("</Shape>");
        return Ok(b.into_bytes());
    }
    b.push_str("<Section N='Connection'>");
    write_connection_row(&mut b, 0, s.width * 0.5, "Width*0.5", s.height, "Height*1");
    write_connection_row(&mut b, 1, s.width, "Width*1", s.height * 0.5, "Height*0.5");
    write_connection_row(&mut b, 2, s.width * 0.5, "Width*0.5", 0.0, "Height*0");
    write_connection_row(&mut b, 3, 0.0, "Width*0", s.height * 0.5, "Height*0.5");
    b.push_str("</Section>");
    b.push_str("<Section N='Geometry' IX='0'>");
    write_cell(&mut b, "NoFill", ZERO);
    write_cell(&mut b, "NoLine", ZERO);
    write_cell(&mut b, "NoShow", ZERO);
    write_cell(&mut b, "NoSnap", ZERO);
    write_cell(&mut b, "NoQuickDrag", ZERO);
    if s.geom == vsdx_path::RECT {
        write_point_row(&mut b, "RelMoveTo", 1, ZERO, ZERO);
        write_point_row(&mut b, "RelLineTo", 2, ONE, ZERO);
        write_point_row(&mut b, "RelLineTo", 3, ONE, ONE);
        write_point_row(&mut b, "RelLineTo", 4, ZERO, ONE);
        write_point_row(&mut b, "RelLineTo", 5, ZERO, ZERO);
    } else {
        b.push_str("<Row T='Ellipse' IX='1'>");
        write_formula_cell(&mut b, "X", &format_inches(s.width * 0.5), "Width*0.5");
        write_formula_cell(&mut b, "Y", &format_inches(s.height * 0.5), "Height*0.5");
        write_formula_cell(&mut b, "A", &format_inches(s.width), "Width*1");
        write_formula_cell(&mut b, "B", &format_inches(s.height * 0.5), "Height*0.5");
        write_formula_cell(&mut b, "C", &format_inches(s.width * 0.5), "Width*0.5");
        write_formula_cell(&mut b, "D", &format_inches(s.height), "Height*1");
        b.push_str("</Row>");
    }
    b.push_str("</Section></Shape>");
    Ok(b.into_bytes())
}

/// zero and one are the stored boolean and unit-square values ("0", "1").
pub(crate) const ZERO: &str = "0";

pub(crate) const ONE: &str = "1";

/// writeCell writes one value cell: <Cell N='name' V='value'/>.
pub(crate) fn write_cell(b: &mut String, name: &str, value: &str) {
    let _ = write!(b, "<Cell N='{name}' V='{value}'/>");
}

/// writeFormulaCell writes one cell with a formula:
/// <Cell N='name' V='value' F='formula'/>.
pub(crate) fn write_formula_cell(b: &mut String, name: &str, value: &str, formula: &str) {
    let _ = write!(b, "<Cell N='{name}' V='{value}' F='{formula}'/>");
}

/// writeConnectionRow writes one Connection row at IX ix: the point at
/// (xVal, yVal) with the Width*/Height* formulas xFormula and yFormula.
pub(crate) fn write_connection_row(
    b: &mut String,
    ix: i64,
    x_val: f64,
    x_formula: &str,
    y_val: f64,
    y_formula: &str,
) {
    let _ = write!(b, "<Row T='Connection' IX='{ix}'>");
    write_formula_cell(b, "X", &format_inches(x_val), x_formula);
    write_formula_cell(b, "Y", &format_inches(y_val), y_formula);
    b.push_str("</Row>");
}

/// writePointRow writes one unit-square corner row: <Row T='typ' IX='ix'>
/// with unit cells X xVal and Y yVal.
pub(crate) fn write_point_row(b: &mut String, typ: &str, ix: i64, x_val: &str, y_val: &str) {
    let _ = write!(b, "<Row T='{typ}' IX='{ix}'>");
    write_cell(b, "X", x_val);
    write_cell(b, "Y", y_val);
    b.push_str("</Row>");
}

/// flipBool writes a flip flag as Visio stores it ("0" or "1").
pub(crate) fn flip_bool(flip: bool) -> &'static str {
    if flip { ONE } else { ZERO }
}
