use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// applyCommand is the grammar and help of xlsx apply.
pub(crate) fn apply_command() -> Rc<cli::Command> {
    todo!()
}

/// createCommand is the grammar and help of xlsx create.
pub(crate) fn create_command() -> Rc<cli::Command> {
    todo!()
}

/// App returns the xlsx application, released as version.
pub fn app(version: &str) -> Rc<cli::App> {
    todo!()
}
