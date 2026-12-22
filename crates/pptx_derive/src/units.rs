use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// EMU is a length as stored in DrawingML: whole English Metric Units.
/// Stored coordinates and extents are EMU; values derived through group
/// scaling are fractional and stay float64 until they are written.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EMU(pub i64);

/// EMUPerPoint is the number of EMU in one point.
pub const EMU_PER_POINT: i64 = 12700;

/// Points is a length in points, the unit the views show by default.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Points(pub f64);

impl EMU {
    /// Points converts a stored length to points.
    pub fn points(self) -> Points {
        todo!()
    }
}

impl Points {
    /// ToEMU converts points to (fractional) EMU.
    pub fn to_emu(self) -> f64 {
        todo!()
    }
}

/// RoundEMU rounds a derived length to the nearest whole EMU, halves away
/// from zero, so that rounding d and -d gives opposite results.
pub fn round_emu(v: f64) -> EMU {
    todo!()
}

/// Angle is an angle as stored in DrawingML: 60000ths of a degree.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Angle(pub i64);

/// AngleUnit is the number of Angle units in one degree.
pub const ANGLE_UNIT: i64 = 60000;

impl Angle {
    /// Degrees converts a stored angle to degrees.
    pub fn degrees(self) -> f64 {
        todo!()
    }
}

/// RoundAngle rounds degrees to the nearest stored angle.
pub fn round_angle(deg: f64) -> Angle {
    todo!()
}

/// FormatNum formats a number with at most two decimals, trimming zeros
/// (geom.FormatNum, the one formatting rule of the views and of the
/// property codecs, shared with vsdx).
pub fn format_num(f: f64) -> String {
    todo!()
}

gostd::sentinel! {
    /// ErrAbsent is wrapped by readers when an attribute or element is not
    /// written.
    pub fn err_absent = "not written"
}

/// AttrError is an attribute that is absent or cannot be read as its
/// schema type.
#[derive(Clone, Debug)]
pub struct AttrError {
    /// qualified names as written
    pub elem: String,
    pub attr: String,
    /// the value as written; "" if absent
    pub value: String,
    /// ErrAbsent or the parse failure
    pub err: gostd::Error,
}

impl gostd::ErrorValue for AttrError {
    fn message(&self) -> String {
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
}

/// elemName returns the element name, or a missing marker.
pub(crate) fn elem_name(n: impl Into<Option<Node>>) -> String {
    todo!()
}

/// AttrInt reads an integer attribute (xsd:int or xsd:long). It fails with
/// an *AttrError wrapping ErrAbsent when the attribute is not written, and
/// with one wrapping the parse error when it is not an integer.
pub fn attr_int(n: impl Into<Option<Node>>, name: &str) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// AttrEMU reads a coordinate attribute (ST_Coordinate,
/// ST_PositiveCoordinate) written as whole EMU. Universal measures such as
/// "2.5in" are reported as unreadable rather than converted.
pub fn attr_emu(n: impl Into<Option<Node>>, name: &str) -> std::result::Result<EMU, gostd::Error> {
    todo!()
}

/// AttrAngle reads an ST_Angle attribute.
pub fn attr_angle(n: impl Into<Option<Node>>, name: &str) -> std::result::Result<Angle, gostd::Error> {
    todo!()
}

/// AttrBool reads an xsd:boolean attribute: "true", "1", "false" or "0".
/// Anything else is an error, never false.
pub fn attr_bool(n: impl Into<Option<Node>>, name: &str) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// Absent reports whether err says only that the value is not written.
pub fn absent(err: &gostd::Error) -> bool {
    todo!()
}

/// OrDefault returns v when err is nil, the schema default def when err
/// says only that the attribute is absent, and err otherwise. Use it only
/// with the default the schema states for that attribute; dflt reports
/// whether the default applied.
pub fn or_default<T: Clone + 'static>(v: &T, err: Option<&gostd::Error>, def: &T) -> std::result::Result<(T, bool), gostd::Error> {
    todo!()
}
