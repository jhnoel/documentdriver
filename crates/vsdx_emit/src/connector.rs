use crate::*;
use std::fmt::Write;
use vsdx_vsd::format_inches;

/// End is one end of a new connector: its point in the parent's space
/// (inches, y up) and, when glued, the target shape's ID and connection
/// point number (1-based, Connections.Xn). Only point glue is written:
/// it is the master-less glued form the corpus holds (apache-poi
/// 60973.vsdx); whole-shape glue needs Visio's routing and is refused by
/// the op.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct End {
    pub x: f64,
    pub y: f64,
    pub glued: bool,
    pub target: u32,
    pub point: i64,
}

/// ConnectorXML returns a master-less 1-D Shape element with ID id: the
/// transform cells of formula.OneD with their formulas
/// ((BeginX+EndX)/2, SQRT(...), ATAN2(...), Width*0.5), BeginX/Y and
/// EndX/Y (a glued end with F="PAR(PNT(Sheet.N!Connections.Xn,
/// Sheet.N!Connections.Yn))"), a Geometry section with NoFill 1, MoveTo
/// (0,0) and LineTo (Width,0) (X with F="Width*1"), styles 3, and the
/// Connect rows of its glued ends (FromPart 9 or 12, ToPart 100+n-1).
/// ok is false (no bytes) when the ends coincide (OneD refuses), when any
/// end coordinate is NaN or infinite, or when a glued end has Point < 1
/// (it would write Connections.X0 and ToPart 99) or Target 0. Chunk K4,
/// K4F.
pub fn connector_xml(id: u32, begin: End, end: End) -> Option<(Vec<u8>, Vec<Vec<u8>>)> {
    if [begin.x, begin.y, end.x, end.y]
        .iter()
        .any(|v| !v.is_finite())
    {
        return None;
    }
    if [begin, end]
        .iter()
        .any(|e| e.glued && (e.point < 1 || e.target == 0))
    {
        return None;
    }
    let (pin_x, pin_y, width, angle, true) = vsdx_formula::one_d(begin.x, begin.y, end.x, end.y)
    else {
        return None;
    };
    let mut b = String::with_capacity(1024);
    let _ = write!(
        b,
        "<Shape ID='{id}' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'>"
    );
    write_formula_cell(
        &mut b,
        vsdx_vsd::CELL_PIN_X,
        &format_inches(pin_x),
        "(BeginX+EndX)/2",
    );
    write_formula_cell(
        &mut b,
        vsdx_vsd::CELL_PIN_Y,
        &format_inches(pin_y),
        "(BeginY+EndY)/2",
    );
    write_formula_cell(
        &mut b,
        vsdx_vsd::CELL_WIDTH,
        &format_inches(width),
        "SQRT((EndX-BeginX)^2+(EndY-BeginY)^2)",
    );
    write_cell(&mut b, vsdx_vsd::CELL_HEIGHT, &format_inches(0.0));
    write_formula_cell(
        &mut b,
        vsdx_vsd::CELL_LOC_PIN_X,
        &format_inches(width * 0.5),
        "Width*0.5",
    );
    write_formula_cell(
        &mut b,
        vsdx_vsd::CELL_LOC_PIN_Y,
        &format_inches(0.0),
        "Height*0.5",
    );
    write_formula_cell(
        &mut b,
        vsdx_vsd::CELL_ANGLE,
        &format_inches(angle),
        "ATAN2(EndY-BeginY,EndX-BeginX)",
    );
    write_cell(&mut b, vsdx_vsd::CELL_FLIP_X, ZERO);
    write_cell(&mut b, vsdx_vsd::CELL_FLIP_Y, ZERO);
    write_end_cell(&mut b, vsdx_vsd::CELL_BEGIN_X, begin.x, begin);
    write_end_cell(&mut b, vsdx_vsd::CELL_BEGIN_Y, begin.y, begin);
    write_end_cell(&mut b, vsdx_vsd::CELL_END_X, end.x, end);
    write_end_cell(&mut b, vsdx_vsd::CELL_END_Y, end.y, end);
    b.push_str("<Section N='Geometry' IX='0'>");
    write_cell(&mut b, "NoFill", ONE);
    write_cell(&mut b, "NoLine", ZERO);
    write_cell(&mut b, "NoShow", ZERO);
    write_cell(&mut b, "NoSnap", ZERO);
    write_cell(&mut b, "NoQuickDrag", ZERO);
    write_point_row_formula(&mut b, "MoveTo", 1, ZERO, "Width*0", ZERO);
    write_point_row_formula(&mut b, "LineTo", 2, &format_inches(width), "Width*1", ZERO);
    b.push_str("</Section></Shape>");
    let mut connects = Vec::new();
    if begin.glued {
        connects.push(connect_xml(id, vsdx_vsd::FROM_CELL_BEGIN, 9, begin));
    }
    if end.glued {
        connects.push(connect_xml(id, vsdx_vsd::FROM_CELL_END, 12, end));
    }
    Some((b.into_bytes(), connects))
}

/// writeEndCell writes one BeginX/Y or EndX/Y cell: the stored value with
/// the PAR(PNT(...)) glue formula when e.Glued, the value alone otherwise.
pub(crate) fn write_end_cell(b: &mut String, name: &str, value: f64, e: End) {
    if e.glued {
        write_formula_cell(b, name, &format_inches(value), &glue_formula(e));
    } else {
        write_cell(b, name, &format_inches(value));
    }
}

/// glueFormula returns the point-glue formula of one end:
/// PAR(PNT(Sheet.Target!Connections.XPoint,Sheet.Target!Connections.YPoint)).
pub(crate) fn glue_formula(e: End) -> String {
    let End { target, point, .. } = e;
    format!("PAR(PNT(Sheet.{target}!Connections.X{point},Sheet.{target}!Connections.Y{point}))")
}

/// writePointRowFormula writes one Geometry row: <Row T='typ' IX='ix'>
/// with X xVal under formula xFormula and a plain Y yVal.
pub(crate) fn write_point_row_formula(
    b: &mut String,
    typ: &str,
    ix: i64,
    x_val: &str,
    x_formula: &str,
    y_val: &str,
) {
    let _ = write!(b, "<Row T='{typ}' IX='{ix}'>");
    write_formula_cell(b, "X", x_val, x_formula);
    write_cell(b, "Y", y_val);
    b.push_str("</Row>");
}

/// connectXML returns one Connect row for a glued end: the connector
/// sheet id, fromCell (BeginX or EndX) and fromPart (9 or 12), to the
/// glued target sheet id, its Connections.Xn point and ToPart 100+n-1.
pub(crate) fn connect_xml(id: u32, from_cell: &str, from_part: i64, e: End) -> Vec<u8> {
    let End { target, point, .. } = e;
    let to_part = point.wrapping_add(99);
    format!(
        "<Connect FromSheet='{id}' FromCell='{from_cell}' FromPart='{from_part}' ToSheet='{target}' ToCell='Connections.X{point}' ToPart='{to_part}'/>"
    )
    .into_bytes()
}
