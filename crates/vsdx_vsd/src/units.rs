use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PointsPerInch converts the stored inches to the points the views show
/// by default (exact: 1 in = 72 pt).
pub const POINTS_PER_INCH: i64 = 72;

/// Number parses a stored V that holds a number ("2.5", "-1E-3",
/// "1.#INF" is refused): ok is false for anything that is not a finite
/// decimal number. Chunk V1.
pub fn number(v: &str) -> Option<f64> {
    todo!()
}

/// Bool parses a stored boolean V ("0", "1", "FALSE", "TRUE" as Visio
/// writes them; format notes section 2): ok is false for anything else.
/// Chunk V1.
pub fn bool(v: &str) -> Option<bool> {
    todo!()
}

/// Color parses a stored colour V written as "#RRGGBB" into the
/// upper-case form "#RRGGBB". An index ("0", "24"), "Themed" and anything
/// else give ok false: indexes are resolved by doc.Document.Color, which
/// uses the document's Colors and BuiltinColor. Chunk V1.
pub fn color(v: &str) -> Option<String> {
    todo!()
}

/// FormatInches writes an inch value as the shortest decimal that reads
/// back to the same double, with no exponent:
/// strconv.FormatFloat(f, 'f', -1, 64), with "-0" written "0". Visio
/// writes up to 17 significant digits (0.01041666666666667), so no digit
/// cap applies. Used by --units in and by P2 writes. Chunk V1.
pub fn format_inches(f: f64) -> String {
    todo!()
}

/// Degrees converts a stored angle (radians, counter-clockwise, y up) to
/// the view's degrees clockwise on a y-down page in [0, 360). Chunk V1.
pub fn degrees(rad: f64) -> f64 {
    todo!()
}

/// TextBackground interprets a stored TextBkgnd value: a number below 1
/// is no background (none), #RRGGBB is that colour (hex), and a number
/// n of 1 or more is the colour of index n-1 (index; Visio stores the
/// index plus one so that 0 is transparent, as libvisio reads it). ok
/// is false for anything else, Themed included.
pub fn text_background(v: &str) -> Option<(bool, String, i64)> {
    todo!()
}

/// EMUPerInch converts a DrawingML length in English Metric Units (a
/// theme part's line width, ISO/IEC 29500-1 20.1.10.16
/// ST_LineWidth) to inches.
pub const EMU_PER_INCH: i64 = 914400;
