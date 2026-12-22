use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrUnavailable is returned by Compute when LibreOffice cannot be run:
    /// no soffice binary, or a build without process support (wasip1). The
    /// CLI refuses `--recalc` with it (operation_failed, path --recalc, a
    /// hint naming DD_SOFFICE).
    pub fn err_unavailable = "recalc: LibreOffice (soffice) is not available"
}

/// Options control Compute.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Options {
    /// Soffice is the soffice binary; "" looks at $DD_SOFFICE, then PATH.
    pub soffice: String,
    /// Timeout bounds the conversion (0: two minutes); a run past it is
    /// killed and is an error.
    pub timeout: gostd::time::Duration,
}

/// Value is one formula cell's value as LibreOffice computed it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Value {
    /// Sheet is the sheet's name; Row and Col the cell.
    pub sheet: String,
    pub row: i64,
    pub col: i64,
    /// T is the cell's t as LibreOffice wrote it ("" for a number, "str",
    /// "b", "e"); V its <v> text.
    pub t: String,
    pub v: String,
}

/// Values returns the formula cells' values of xlsx, LibreOffice's
/// converted workbook (chunk K10): every worksheet, every cell with an
/// <f> and a <v>, in sheet then row-major order. Shared strings are
/// resolved (a t="s" value becomes t="str" with its text), so the values
/// can be spliced into a workbook with other shared strings.
pub fn values(xlsx: &[u8]) -> std::result::Result<Vec<Value>, gostd::Error> {
    todo!()
}
