use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

///
// PORT: the Go variable files (fonts.go:12); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn files() -> () {
    todo!()
}

/// Bytes returns the bytes of the embedded font file name
/// (LiberationSans-Bold.ttf).
pub fn bytes(name: &str) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}
