use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Category is which style attribute of a shape governs a cell when the
/// shape and its master leave it out (format notes section 2,
/// inheritance step 3).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Category {
    #[default]
    NoStyle = 0,
    LineCategory = 1,
    FillCategory = 2,
    TextCategory = 3,
    PageCategory = 4,
}

/// StyleCategory returns the category of a shape-level cell, or of a
/// section's cells (Character, Paragraph, Tabs are text). The table
/// is designer-owned with provenance (MS-VSDX StyleSheet_Type and the
/// ShapeSheet reference); a cell not on it is NoStyle and never comes
/// from a style. Chunk V1 fills the table from the design note.
pub fn style_category(section: &str, cell: &str) -> Category {
    todo!()
}
