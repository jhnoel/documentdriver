use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// idSpaceError returns err as the refusal of an op that needs a new
/// shape ID on page when the page has none left (edit.ErrIDSpace):
/// operation_failed at at, naming the page. Any other err is returned
/// unchanged.
pub(crate) fn id_space_error(err: &gostd::Error, page: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
