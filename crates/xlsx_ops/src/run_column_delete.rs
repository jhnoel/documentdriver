use crate::*;
use std::rc::Rc;
use xlsx_formula::{Edit, EditKind};

/// ColumnDelete is column.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ColumnDelete {
    #[tag(json = "at", doc = "The columns: Budget!C:E.")]
    pub at: ColsAddress,
}

impl Spec for ColumnDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        ColumnDelete::run(self, env)
    }
}

/// opColumnDelete is column.delete's entry in the operation table.
pub(crate) fn op_column_delete() -> OpDef {
    let op = new_op::<ColumnDelete>(
        "column.delete",
        "Deletes columns; the columns to the right move left, references into the deleted columns become #REF!, and ranges across them shrink. A hyperlink, validation or conditional format whose cells are all deleted goes; one that loses its top left cell keeps its rules for the cells left. Each formula left with #REF! is a ref_error hazard. A deleted column's filter criteria go.",
    );
    OpDef {
        adjusts: texts(STRUCTURAL_ADJUSTS),
        refuses: STRUCTURAL_REFUSES.to_vec(),
        ..op
    }
}

impl ColumnDelete {
    /// Run is shift.Apply with the delete (designer-owned glue, structural.go).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let ed = Edit {
            kind: EditKind::DeleteCols,
            at: a.from,
            count: a.to - a.from + 1,
            ..Edit::default()
        };
        env.structural(&a.sheet, ed, &xlsx_model::cols(&a.sheet, a.from, a.to))
    }
}
