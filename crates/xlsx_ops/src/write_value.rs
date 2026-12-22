use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// facts reads what PlanCell needs about (row, col) of s. A styles part
    /// that cannot be read (*edit.Unreadable) is not an error here: the
    /// facts say no style can be added (HasStyles false, the format General)
    /// and stylesErr is that fault, which only a write that needs a style
    /// reports (contract §10: a defect elsewhere never blocks a write).
    pub(crate) fn facts(&self, s: &xlsx_edit::Sheet, row: i64, col: i64) -> std::result::Result<(CellFacts, Option<gostd::Error>), gostd::Error> {
        todo!()
    }

    /// cellFacts reads the facts of (row, col) of s that need no styles.
    pub(crate) fn cell_facts(&self, s: &xlsx_edit::Sheet, row: i64, col: i64) -> std::result::Result<CellFacts, gostd::Error> {
        todo!()
    }

    /// writeValue writes v into (row, col) of s: nothing when v is what read
    /// shows for the cell (unchanged: wrote false, no bytes touched, no
    /// refusal), else facts, PlanCell, then the plan (unshare, date style,
    /// ClearCell or RenderCell and SetCell). Refusals name field.
    pub(crate) fn write_value(&self, s: &xlsx_edit::Sheet, row: i64, col: i64, v: &CellValue, field: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// qualify sets a kernel refusal's field and puts the sheet in its detail.
    pub(crate) fn qualify(&self, err: &gostd::Error, sheet_name: &str, field: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// unshare turns the shared group whose master is (row, col) into plain
    /// formulas: every other member gets formula.Translate of the master's
    /// text through Sheet.SetFormula, so that the master can be overwritten
    /// without orphaning a child (E5). Members are the cells inside the
    /// master's ref carrying its si without text. A master whose ref does not
    /// parse is refused (operation_failed): its children cannot be found.
    pub(crate) fn unshare(&self, s: &xlsx_edit::Sheet, row: i64, col: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
