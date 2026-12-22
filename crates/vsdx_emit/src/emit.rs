use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
pub fn shape_xml(s: &mut Shape) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// zero and one are the stored boolean and unit-square values ("0", "1").
pub(crate) const ZERO: &str = "0";

pub(crate) const ONE: &str = "1";

/// writeCell writes one value cell: <Cell N='name' V='value'/>.
pub(crate) fn write_cell(b: &mut String, name: &str, value: &str) {
    todo!()
}

/// writeFormulaCell writes one cell with a formula:
/// <Cell N='name' V='value' F='formula'/>.
pub(crate) fn write_formula_cell(b: &mut String, name: &str, value: &str, formula: &str) {
    todo!()
}

/// writeConnectionRow writes one Connection row at IX ix: the point at
/// (xVal, yVal) with the Width*/Height* formulas xFormula and yFormula.
pub(crate) fn write_connection_row(b: &mut String, ix: i64, x_val: f64, x_formula: &str, y_val: f64, y_formula: &str) {
    todo!()
}

/// writePointRow writes one unit-square corner row: <Row T='typ' IX='ix'>
/// with unit cells X xVal and Y yVal.
pub(crate) fn write_point_row(b: &mut String, typ: &str, ix: i64, x_val: &str, y_val: &str) {
    todo!()
}

/// flipBool writes a flip flag as Visio stores it ("0" or "1").
pub(crate) fn flip_bool(flip: bool) -> String {
    todo!()
}
