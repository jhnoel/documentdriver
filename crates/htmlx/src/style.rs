use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// StyleDecl is one CSS declaration.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StyleDecl {
    pub name: String,
    pub value: String,
}

/// StyleDecls parses an inline style into declarations sorted by property
/// name (a later duplicate replaces an earlier one). Names are lowercased;
/// values may not hold control characters, < > { }, url( or !; "unset"
/// values are dropped.
pub fn style_decls(css: &str) -> std::result::Result<Vec<StyleDecl>, gostd::Error> {
    todo!()
}
