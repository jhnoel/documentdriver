use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FindSectPr returns the w:sectPr a body block (w:p or w:tbl) carries:
/// a paragraph's w:pPr/w:sectPr, else the first w:sectPr anywhere below
/// the block, else nil.
pub fn find_sect_pr(block: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

/// InsidePPr reports whether n sits in a w:pPr below paragraph p (a
/// paragraph-mark or property marker, not a content wrapper); false once
/// the walk up from n reaches p or the root.
pub fn inside_p_pr(n: Node, p: Node) -> bool {
    todo!()
}
