use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// DeleteFieldRows deletes the Field section rows of the shape at shape
    /// whose row IX is in ixs, and the Field section itself when no row is
    /// left, so a text.set that drops fields leaves no row an fld could
    /// point at. The field's Text side is the caller's (SetText); this
    /// touches only the shape's own Field section and leaves every other
    /// row. A missing shape is an ErrNotFound error; a shape without a
    /// Field section has nothing to delete. Chunk CC11.
    pub fn delete_field_rows(&self, shape: &str, ixs: &[i64]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
