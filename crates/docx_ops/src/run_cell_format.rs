use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FormatCell is cell.format (docxdriver's format_cell).
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct FormatCell {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "format")]
    pub format: CellFormat,
}

impl Spec for FormatCell {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCellFormat is cell.format's entry in the operation table.
// PORT: the Go variable opCellFormat (run_cell_format.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_cell_format() -> OpDef {
    todo!()
}

/// cellClears are the cell properties clear removes, by field.
pub(crate) static CELL_CLEARS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("borders", "tcBorders"),
    ("fill", "shd"),
    ("padding", "tcMar"),
    ("vertical_alignment", "vAlign"),
    ("width", "tcW"),
]));

impl CellFormat {
    /// sets reports whether the format sets any cell property.
    pub(crate) fn sets(&self) -> bool {
        todo!()
    }
}

impl Env {
    /// logicalCell resolves a cell address to the cells that make up the
    /// logical cell: the cell itself, or a vertical merge's restart and its
    /// continuations. A continuation or a legacy w:hMerge cell is refused: the
    /// logical cell is addressed by its restart, and hMerge is not modelled.
    pub(crate) fn logical_cell(&self, at: &str) -> std::result::Result<(TableTarget, Vec<Node>), gostd::Error> {
        todo!()
    }
}

impl FormatCell {
    /// Run formats a logical cell (tables.rs format_cell): its width, borders,
    /// margins, fill and vertical alignment, on every physical cell of a
    /// vertical merge, each recorded as a w:tcPrChange; direct mode accepts
    /// them. A cell with a pending property change is refused.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl CellFormat {
    /// apply writes the cell format into one w:tcPr.
    pub(crate) fn apply(&self, w: &PropWriter) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
