use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Bounds is a rectangle of cells grown cell by cell: rows R1..R2 and
/// columns C1..C2, 1-based; OK is false until the first Add. The private
/// bounds in this package goes in M7.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Bounds {
    pub r1: i64,
    pub c1: i64,
    pub r2: i64,
    pub c2: i64,
    pub ok: bool,
}

impl Bounds {
    /// Add grows b to hold the cell at row r, column c.
    pub fn add(&mut self, r: i64, c: i64) {
        todo!()
    }
}
