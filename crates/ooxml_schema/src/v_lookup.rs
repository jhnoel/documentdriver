use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// vTables returns the generated Visio tables for the lookups that
/// dispatch by table prefix.
pub(crate) fn v_tables() -> (&'static [(&'static str, &'static [Slot])], &'static [(&'static str, &'static [(&'static str, &'static str)])], &'static [(&'static str, Simple)]) {
    todo!()
}

/// vRootType returns the type of the global Visio element local and
/// whether it is one of the 12 roots.
pub(crate) fn v_root_type(local: &str) -> Option<&'static str> {
    todo!()
}
