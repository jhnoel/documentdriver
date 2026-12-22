use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Value is a date or time read from a serial.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Value {
    /// Key is "date" for the Date and DateTime kinds (a date serial) and
    /// "time" for the Time kind (a fraction of a day).
    pub key: String,
    /// Text is the value in its text form.
    pub text: String,
}

/// The 1900 system has no 1900-02-29: serials below 61 are ambiguous
/// (Excel's fake 1900-02-29 shifts the days before 1900-03-01), so
/// they are refused. Serial 61 is 1900-03-01 and 2958465 is 9999-12-31.
pub(crate) const DATE1900_LOW: i64 = 61;

pub(crate) const DATE1900_HI: i64 = 2958466;

/// The 1904 system starts at serial 0 (1904-01-01) and ends at 2957003
/// (9999-12-31).
pub(crate) const DATE1904_LOW: i64 = 0;

pub(crate) const DATE1904_HI: i64 = 2957004;

/// The two date systems' epochs: serial 0 of the 1900 system is
/// 1899-12-30 (so 1900-03-01, past Excel's fictitious 1900-02-29, is
/// date1900Low) and of the 1904 system 1904-01-01.
// PORT: the Go variable epoch1900 (serial.go:35); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn epoch1900() -> gostd::time::Time {
    todo!()
}

// PORT: the Go variable epoch1904 (serial.go:36); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn epoch1904() -> gostd::time::Time {
    todo!()
}

/// Serial converts the serial v of a cell whose number format classifies
/// as k to its text form. date1904 selects the 1904 date system; the Time
/// kind is the same in either. It reports false when the kind holds no date
/// or time, or when v is not a valid serial for the kind and date system.
///
/// v is rounded to the nearest whole second, halves away from zero, before
/// its date and time are split, so a value at 23:59:59.6 rolls into the
/// next day.
pub fn serial(v: f64, date1904: bool, k: Kind) -> Option<Value> {
    todo!()
}

/// Hidden reports which part of serial v a date or time form of kind k
/// leaves out: "time" when k is Date and v has a time of day (after
/// rounding to the second, as Serial rounds), "days" when k is Time and v
/// stores one or more whole days (before rounding), and "" otherwise (including DateTime, which
/// shows both, and values Serial refuses).
pub fn hidden(v: f64, k: Kind) -> String {
    todo!()
}

/// finiteNonNeg reports whether v is finite and not negative.
pub(crate) fn finite_non_neg(v: f64) -> bool {
    todo!()
}

/// splitSerial rounds v to the nearest whole second, halves away from zero,
/// and returns it as whole days and seconds into the day, carrying a
/// rounding that reaches a full day into the next one.
pub(crate) fn split_serial(v: f64) -> (i64, i64) {
    todo!()
}

/// timeOfDay is the fractional part of v as "HH:MM:SS", rounded to the
/// nearest whole second (halves away from zero). A rounding that reaches
/// midnight wraps to 00:00:00: a Time has no date to carry into.
pub(crate) fn time_of_day(v: f64) -> String {
    todo!()
}

/// hms formats seconds into a day as "HH:MM:SS".
pub(crate) fn hms(secs: i64) -> String {
    todo!()
}
