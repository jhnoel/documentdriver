use gostd::fmt::q;
use gostd::math;
use ooxml_tree::Node;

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
        Points(self.0 as f64 / EMU_PER_POINT as f64)
    }
}

impl Points {
    /// ToEMU converts points to (fractional) EMU.
    pub fn to_emu(self) -> f64 {
        self.0 * EMU_PER_POINT as f64
    }
}

/// RoundEMU rounds a derived length to the nearest whole EMU, halves away
/// from zero, so that rounding d and -d gives opposite results.
pub fn round_emu(v: f64) -> EMU {
    EMU(math::to_int(v.round()))
}

/// Angle is an angle as stored in DrawingML: 60000ths of a degree.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Angle(pub i64);

/// AngleUnit is the number of Angle units in one degree.
pub const ANGLE_UNIT: i64 = 60000;

impl Angle {
    /// Degrees converts a stored angle to degrees.
    pub fn degrees(self) -> f64 {
        self.0 as f64 / ANGLE_UNIT as f64
    }
}

/// RoundAngle rounds degrees to the nearest stored angle.
pub fn round_angle(deg: f64) -> Angle {
    Angle(math::to_int((deg * ANGLE_UNIT as f64).round()))
}

/// FormatNum formats a number with at most two decimals, trimming zeros
/// (geom.FormatNum, the one formatting rule of the views and of the
/// property codecs, shared with vsdx).
pub fn format_num(f: f64) -> String {
    geom::format_num(f)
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

impl AttrError {
    /// An AttrError as an error value.
    pub(crate) fn new(elem: &str, attr: &str, value: &str, err: gostd::Error) -> gostd::Error {
        gostd::Error::of(AttrError {
            elem: elem.to_string(),
            attr: attr.to_string(),
            value: value.to_string(),
            err,
        })
    }
}

impl gostd::ErrorValue for AttrError {
    /// Error describes the element, attribute, and failure.
    fn message(&self) -> String {
        if self.err.is(&err_absent()) {
            return format!("{}@{} is not written", self.elem, self.attr);
        }
        format!(
            "{}@{}={}: {}",
            self.elem,
            self.attr,
            q(&self.value),
            self.err
        )
    }
    /// Unwrap returns the underlying error.
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        vec![self.err.clone()]
    }
}

/// elemName returns the element name, or a missing marker.
pub(crate) fn elem_name(n: impl Into<Option<Node>>) -> String {
    n.into()
        .map_or("(missing element)", |n| n.name())
        .to_string()
}

/// AttrInt reads an integer attribute (xsd:int or xsd:long). It fails with
/// an *AttrError wrapping ErrAbsent when the attribute is not written, and
/// with one wrapping the parse error when it is not an integer.
pub fn attr_int(n: impl Into<Option<Node>>, name: &str) -> std::result::Result<i64, gostd::Error> {
    let n = n.into();
    let Some(s) = n.and_then(|n| n.attr(name)) else {
        return Err(AttrError::new(&elem_name(n), name, "", err_absent()));
    };
    gostd::strconv::parse_int(&s, 10, 64).map_err(|_| {
        AttrError::new(
            &elem_name(n),
            name,
            &s,
            gostd::errors::new("not an integer"),
        )
    })
}

/// AttrEMU reads a coordinate attribute (ST_Coordinate,
/// ST_PositiveCoordinate) written as whole EMU. Universal measures such as
/// "2.5in" are reported as unreadable rather than converted.
pub fn attr_emu(n: impl Into<Option<Node>>, name: &str) -> std::result::Result<EMU, gostd::Error> {
    attr_int(n, name).map(EMU)
}

/// AttrAngle reads an ST_Angle attribute.
pub fn attr_angle(
    n: impl Into<Option<Node>>,
    name: &str,
) -> std::result::Result<Angle, gostd::Error> {
    attr_int(n, name).map(Angle)
}

/// AttrBool reads an xsd:boolean attribute: "true", "1", "false" or "0".
/// Anything else is an error, never false.
pub fn attr_bool(
    n: impl Into<Option<Node>>,
    name: &str,
) -> std::result::Result<bool, gostd::Error> {
    let n = n.into();
    let Some(s) = n.and_then(|n| n.attr(name)) else {
        return Err(AttrError::new(&elem_name(n), name, "", err_absent()));
    };
    match gostd::strings::trim_space(&s) {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(AttrError::new(
            &elem_name(n),
            name,
            &s,
            gostd::errors::new("not an xsd:boolean"),
        )),
    }
}

/// Absent reports whether err says only that the value is not written.
pub fn absent(err: &gostd::Error) -> bool {
    err.is(&err_absent())
}

/// OrDefault returns v when err is nil, the schema default def when err
/// says only that the attribute is absent, and err otherwise. Use it only
/// with the default the schema states for that attribute; dflt reports
/// whether the default applied.
pub fn or_default<T: Clone + 'static>(
    v: &T,
    err: Option<&gostd::Error>,
    def: &T,
) -> std::result::Result<(T, bool), gostd::Error> {
    match err {
        None => Ok((v.clone(), false)),
        Some(e) if absent(e) => Ok((def.clone(), true)),
        Some(e) => Err(e.clone()),
    }
}

/// defaulted is or_default of a reader's result, without the flag.
pub(crate) fn defaulted<T: Clone + 'static>(r: gostd::Result<T>, def: T) -> gostd::Result<T> {
    match r {
        Ok(v) => Ok(v),
        Err(e) => or_default(&def, Some(&e), &def).map(|(v, _)| v),
    }
}
