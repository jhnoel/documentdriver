use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// AppendNumber appends f in the form encoding/json writes a float64: the
/// shortest decimal that reads back to the same double, in plain notation
/// for magnitudes in [1e-6, 1e21) and in exponent notation otherwise, with
/// the exponent's leading zero dropped ("1e-7", "1e+21"). This is "the
/// shortest form that reads back to the same double" of §7a, and the text
/// find matches numbers against, so the two never disagree.
///
/// f must be finite; a reader never builds a NaN or an infinity (the
/// cell is left out with a note), and AppendNumber writes "null" for one
/// rather than invalid JSON.
pub fn append_number(b: &mut [u8], f: f64) -> Vec<u8> {
    todo!()
}

/// FormatNumber is AppendNumber as a string.
pub fn format_number(f: f64) -> String {
    todo!()
}

/// ParseNumber parses the text of a numeric <v> (xsd:double as Excel
/// writes it: "1200", "0.1", "1E-3", "-0"). It refuses what strconv
/// accepts but a cell may not hold: NaN and infinities in any spelling,
/// hexadecimal floats, underscores, and leading or trailing space. ok is
/// false for those, and the reader leaves the cell out with a note.
pub fn parse_number(s: &str) -> Option<f64> {
    todo!()
}
