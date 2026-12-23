use crate::*;
use std::rc::Rc;

/// CellSplit is cell.split.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CellSplit {
    #[tag(
        json = "at",
        doc = "The merged range, exactly as read lists it in merges: Budget!A1:C1."
    )]
    pub at: RangeAddress,
}

impl Spec for CellSplit {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        CellSplit::run(self, env)
    }
}

/// opCellSplit is cell.split's entry in the operation table.
pub(crate) fn op_cell_split() -> OpDef {
    let op = new_op::<CellSplit>("cell.split", "Splits a merged range back into its cells.");
    OpDef {
        rules: split_rules(),
        refuses: vec![no("a range that is not a merged range").code(cli::CODE_NOT_FOUND)],
        ..op
    }
}

impl CellSplit {
    /// Run (chunk G10) removes the mergeCell whose ref is the range; a range
    /// that is not a merge is not_found (path at). An emptied mergeCells is
    /// removed (R7). Changed: the range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let at = |e| from_edit(e, "at");
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        let merges = s.element("mergeCells").map_err(at)?.unwrap_or_default();
        let area = format!(
            "{}:{}",
            xlsx_model::cell_key(a.r1, a.c1),
            xlsx_model::cell_key(a.r2, a.c2)
        );
        let updated = remove_merge(&merges, &area).map_err(at)?;
        s.set_element("mergeCells", &updated).map_err(at)?;
        env.changed_facts(
            &a.sheet,
            [a.r1, a.c1, a.r2, a.c2],
            xlsx_model::Shows::MERGES,
        );
        Ok(())
    }
}
