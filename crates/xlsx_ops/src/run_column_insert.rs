use crate::*;
use std::rc::Rc;
use xlsx_formula::{Edit, EditKind};

/// ColumnInsert is column.insert.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ColumnInsert {
    #[tag(json = "at", doc = "One column: Budget!C:C.")]
    pub at: ColsAddress,
    #[tag(
        json = "position",
        doc = "Insert before or after at.",
        enum_ = "before,after"
    )]
    pub position: Position,
    #[tag(json = "count", doc = "How many columns.", default_ = "1")]
    pub count: Option<i64>,
}

impl Spec for ColumnInsert {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        ColumnInsert::run(self, env)
    }
}

/// opColumnInsert is column.insert's entry in the operation table.
pub(crate) fn op_column_insert() -> OpDef {
    let op = new_op::<ColumnInsert>(
        "column.insert",
        "Inserts count empty columns before or after a column; the columns to the right move and every reference to them is adjusted.",
    );
    OpDef {
        rules: column_insert_rules(),
        adjusts: texts(STRUCTURAL_ADJUSTS),
        refuses: STRUCTURAL_REFUSES.to_vec(),
        ..op
    }
}

impl ColumnInsert {
    /// Run is shift.Apply with the insert (designer-owned glue, structural.go).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let at = self.at.from + i64::from(self.position.0 == AFTER);
        let ed = Edit {
            kind: EditKind::InsertCols,
            at,
            count: count(self.count),
            ..Edit::default()
        };
        env.structural(&self.at.sheet, ed, "")
    }
}
