use crate::*;
use std::rc::Rc;
use xlsx_formula::{Edit, EditKind};

/// RowDelete is row.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RowDelete {
    #[tag(json = "at", doc = "The rows: Budget!5:7.")]
    pub at: RowsAddress,
}

impl Spec for RowDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        RowDelete::run(self, env)
    }
}

/// opRowDelete is row.delete's entry in the operation table.
pub(crate) fn op_row_delete() -> OpDef {
    let op = new_op::<RowDelete>(
        "row.delete",
        "Deletes rows; the rows below move up, references into the deleted rows become #REF!, and ranges across them shrink.",
    );
    OpDef {
        adjusts: texts(STRUCTURAL_ADJUSTS),
        refuses: texts(STRUCTURAL_REFUSES),
        ..op
    }
}

impl RowDelete {
    /// Run is shift.Apply with the delete (designer-owned glue, structural.go).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let ed = Edit {
            kind: EditKind::DeleteRows,
            at: a.from,
            count: a.to - a.from + 1,
            ..Edit::default()
        };
        env.structural(&a.sheet, ed, &xlsx_model::rows(&a.sheet, a.from, a.to))
    }
}
