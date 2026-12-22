use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// compactResult returns the edit result b (plan.Result's one key per
/// line layout) as compact JSON, the default layout of contract §2;
/// cli.WriteJSON re-indents it for --pretty.
pub(crate) fn compact_result(b: &[u8]) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}
