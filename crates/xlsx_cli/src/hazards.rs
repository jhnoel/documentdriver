use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// hazardsHelp is `xlsx help hazards`: the kinds an apply or create
/// result's hazards take. The integrity check's kinds are generated from
/// integrity.Kinds (ruling C13: one place lists them, never a
/// hand-kept list in the contract); TestHelpHazards checks that every
/// kind findings.go declares is there.
pub(crate) fn hazards_help() -> String {
    todo!()
}
