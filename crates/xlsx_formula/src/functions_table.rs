use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

// PORT: the Go variable functionTable (functions_table.go:5); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn function_table() -> Vec<Function> {
    todo!()
}
