use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// writtenSheet is one shape or page sheet element whose cells the plan
/// wrote, and its part.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct WrittenSheet {
    pub(crate) part: String,
    pub(crate) el: Node,
}

impl Workspace {
    /// noteWritten records that the plan writes cells of the sheet el of
    /// part, once per element, in first-write order.
    pub(crate) fn note_written(&self, part: &str, el: Node) {
        todo!()
    }

    /// cellTarget returns the core's target handle on the sheet el of part
    /// (labelled label) for a cell write, recording el for SettleCells.
    pub(crate) fn cell_target(&self, part: &str, label: &str, el: Node) -> Rc<ooxml_edit::Handle> {
        todo!()
    }
}

/// Settlement is a judge's ruling on one written cell (SettleCells).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum Settlement {
    #[default]
    Keep = 0,
    Restore = 1,
    Drop = 2,
    Follow = 3,
}

/// WrittenCell is one cell SettleCells offers its judge: the sheet it
/// belongs to (a Shape or PageSheet element), its key in that sheet,
/// whether the plan made it, its V, U and F now, and, for a cell of the
/// input, the V, U and F the input stored ("" for an attribute it had
/// not; HadV says whether it had a V).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct WrittenCell {
    /// Part is the name of the part that holds Sheet.
    pub part: String,
    pub sheet: Option<Node>,
    pub key: vsdx_sheet::Key,
    pub made: bool,
    /// PageSheet is true for a cell of a page's PageSheet (pages.xml).
    pub page_sheet: bool,
    pub v: String,
    pub u: String,
    pub f: String,
    pub orig_v: String,
    pub orig_u: String,
    pub orig_f: String,
    pub had_v: bool,
}

impl Workspace {
    /// SettleCells offers judge each cell the plan changed or made in the
    /// sheets of the input whose cells it wrote, and carries out its
    /// rulings, a sheet at a time once all its cells are judged (Follow
    /// depends on the others): Restore puts the input's V, U and F of an input cell back
    /// byte for byte (core.Handle.RestoreAttr), Drop removes a cell the
    /// plan made, then the Row and the Section that held it when the plan
    /// made them and they are now empty. A ruling that does not fit the
    /// cell (Restore of a made cell, Drop of an input cell) is ignored. A
    /// sheet that is no longer in its part's tree, or that the plan made,
    /// is skipped. Each sheet is walked once, into changed or made elements
    /// only, not into its nested shapes. Call it after the plan's last
    /// operation, before anything decides which parts the plan wrote.
    pub fn settle_cells(&self, judge: &mut dyn FnMut(&WrittenCell) -> Settlement) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// judgedCell is one written cell of a sheet, what SettleCells offered
/// the judge for it, and the judge's ruling.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct JudgedCell {
    pub(crate) c: Node,
    pub(crate) wc: WrittenCell,
    pub(crate) ruling: Settlement,
}

impl Workspace {
    /// writtenCell returns what SettleCells offers the judge for cell c of
    /// sheet el (in document d of part), and false for a cell with no key
    /// or a changed cell that is not of the input.
    pub(crate) fn written_cell(&self, d: Document, part: &str, el: Node, c: Node, page: bool) -> Option<WrittenCell> {
        todo!()
    }

    /// settleCell carries out ruling on cell c of sheet el (offered as wc),
    /// through handle h.
    pub(crate) fn settle_cell(&self, h: &ooxml_edit::Handle, el: Node, c: impl Into<Option<Node>>, wc: &WrittenCell, ruling: Settlement) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// inTree reports whether n is root or inside it, walking the parent
/// chain no further than the tokenizer's depth cap.
pub(crate) fn in_tree(n: impl Into<Option<Node>>, root: Node) -> bool {
    todo!()
}

/// writtenCells returns the Cell elements of sheet el that the plan
/// changed or made, in document order: el's own cells and those of its
/// Sections and Rows, descending only into elements that changed or
/// that the plan made, and never into a nested Shapes.
pub(crate) fn written_cells(cw: &ooxml_edit::Workspace, el: Node) -> Vec<Node> {
    todo!()
}

/// cellKey returns the sheet key of Cell c of sheet el, as sheet.Index
/// keys it: a cell of el itself, of a Section, or of a named or indexed
/// Row of a Section. It reports false for a cell, row or section it
/// cannot key (no name, a bad IX).
pub(crate) fn cell_key(el: Node, c: Node) -> Option<vsdx_sheet::Key> {
    todo!()
}
