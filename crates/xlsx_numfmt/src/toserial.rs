use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ToSerial converts the ISO text of a plan's date or time value to a
/// cell serial (chunk K3): "2024-03-01" and "2024-03-01T13:30:00" to days
/// since the date system's epoch (date1904 selects the 1904 system; the
/// 1900 system counts Excel's fictitious 1900-02-29, so 1900-03-01 is
/// 61), "13:30:00" to the fraction of a day. It is Serial's inverse:
/// Serial(ToSerial(s), date1904, k).Text == s for the kind k of s. It
/// reports false for text that is not exactly one of the three forms,
/// a date that is not a calendar date, a time past 23:59:59, and a date
/// before the system's first unambiguous day (1900-03-01; 1904-01-01) or
/// after 9999-12-31.
pub fn to_serial(text: &str, date1904: bool) -> Option<f64> {
    todo!()
}
