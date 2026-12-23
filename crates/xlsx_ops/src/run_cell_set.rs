use crate::*;
use std::rc::Rc;

/// CellSet is cell.set.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct CellSet {
    #[tag(json = "at", doc = "The cell, sheet-qualified: Budget!B2.")]
    pub at: CellAddress,
    #[tag(
        json = "value",
        doc = "The value, in the form read shows (help values); not null: range.clear empties a cell."
    )]
    pub value: CellValue,
}

impl Spec for CellSet {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        CellSet::run(self, env)
    }
}

/// opCellSet is cell.set's entry in the operation table.
pub(crate) fn op_cell_set() -> OpDef {
    OpDef {
        refuses: vec![IN_ARRAY, IN_HEADER, SHARED_FORMULA, NO_STYLES],
        ..new_op::<CellSet>(
            "cell.set",
            "Sets one cell to a value: a number, text, a boolean, an error, a date or time, or a formula (a string starting with =). The cell keeps its format; a date written into a cell whose format shows no date gets the built-in format 14 (date), 22 (date and time) or 21 (time). A formula is written without a cached value, and the saved workbook asks Excel to recalculate on open.",
        )
    }
}

impl CellSet {
    /// Run writes the value (chunk G1; shared code in write_value.go):
    ///
    ///   - not_found: the sheet (path at).
    ///   - unreadable_target: the sheet cannot be edited safely (path at).
    ///   - operation_failed, path at: the cell is a member of a multi-cell
    ///     array formula or a dynamic-array spill, or its anchor (decision
    ///     8); the cell is in a table's header row (decision 13; detail
    ///     names the table).
    ///   - A shared formula's master is unshared first: every other member
    ///     of its group gets its own formula text (formula.Translate) as a
    ///     plain formula, so no member loses its formula; a shared child is
    ///     simply replaced.
    ///   - The cell's s is kept; a new cell takes Sheet.DefaultStyle (R4). A
    ///     date or time into a cell whose number format is not a date or
    ///     time format (numfmt.Classify) gets Styles.WithNumFmt(s, 14, 22 or
    ///     21); a workbook without a styles part gets edit.DefaultStyles
    ///     added for it, and a Strict one refuses a date with
    ///     unreadable_target.
    ///   - Text and errors and booleans and numbers go through
    ///     Sheet.RenderCell; t="s" is never written (decision 11).
    ///   - A value equal to what read shows for the cell (Env.unchanged) is
    ///     a no-op: no bytes, no refusal, no changed unit.
    ///   - Changed: the cell, as a range unit.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let s = env.sheet(&self.at.sheet, "at")?;
        let (row, col) = (self.at.row, self.at.col);
        if env.write_value(&s, row, col, &self.value, "at")? {
            env.changed_range(&s.name(), row, col, row, col);
        }
        Ok(())
    }
}
