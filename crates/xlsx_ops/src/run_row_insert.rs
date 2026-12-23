use crate::*;
use std::rc::Rc;
use xlsx_formula::{Edit, EditKind};

/// RowInsert is row.insert.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RowInsert {
    #[tag(json = "at", doc = "One row: Budget!5:5.")]
    pub at: RowsAddress,
    #[tag(
        json = "position",
        doc = "Insert before or after at.",
        enum_ = "before,after"
    )]
    pub position: Position,
    #[tag(json = "count", doc = "How many rows.", default_ = "1")]
    pub count: Option<i64>,
}

impl Spec for RowInsert {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        RowInsert::run(self, env)
    }
}

/// opRowInsert is row.insert's entry in the operation table.
pub(crate) fn op_row_insert() -> OpDef {
    let op = new_op::<RowInsert>(
        "row.insert",
        "Inserts count empty rows before or after a row; the rows below move down and every reference to them is adjusted.",
    );
    OpDef {
        rules: row_insert_rules(),
        adjusts: texts(STRUCTURAL_ADJUSTS),
        refuses: STRUCTURAL_REFUSES.to_vec(),
        ..op
    }
}

impl RowInsert {
    /// Run is shift.Apply with the insert (designer-owned glue, structural.go).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let at = self.at.from + i64::from(self.position.0 == AFTER);
        let ed = Edit {
            kind: EditKind::InsertRows,
            at,
            count: count(self.count),
            ..Edit::default()
        };
        env.structural(&self.at.sheet, ed, "")
    }
}
