use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CoreEnd returns the end of the numeric part of the number at s[i:]:
/// digits, an optional fraction and an optional exponent. The exponent
/// is taken only when an e or E is followed by an optional sign and a
/// digit, so 1E-4 is one number and a trailing E is a unit.
pub fn core_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// Split parses s, the whole text of one number literal with an
/// optional unit (0.24PT, 25.4MM, 1E-4), into its value and its unit
/// as written. ok is false when s is not one such literal (a sign, a
/// space or anything after the unit's letters included) or its value
/// is not finite.
pub fn split(s: &str) -> Option<(f64, String)> {
    todo!()
}

/// Convert converts v in the given unit to internal units (inches for
/// a length, radians for an angle): the closed list of decision (c)
/// (IN, FT, MM, CM, M, PT, DEG, RAD, and none) plus the implicit units
/// DL, DP, DT (drawing, page and text lengths, already in internal
/// inches) and DA (angle, already in internal radians). Division by
/// the exact per-inch count keeps 25.4MM exactly 1.
pub fn convert(v: f64, unit: &str) -> Option<f64> {
    todo!()
}
