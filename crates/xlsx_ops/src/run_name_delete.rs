use crate::*;
use std::rc::Rc;

/// NameDelete is name.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct NameDelete {
    #[tag(json = "at", doc = "The name: name:Tax_Rate or name:Budget!Local.")]
    pub at: NameAddress,
}

impl Spec for NameDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        NameDelete::run(self, env)
    }
}

/// opNameDelete is name.delete's entry in the operation table.
pub(crate) fn op_name_delete() -> OpDef {
    new_op::<NameDelete>(
        "name.delete",
        "Deletes a defined name. Formulas that use it then show #NAME?.",
    )
}

impl NameDelete {
    /// Run (chunk G15): not_found for the name; it removes the definedName
    /// (and an emptied definedNames, R7) and marks values. Deleted: the
    /// name.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.ws
            .delete_defined_name(&self.at.name, &self.at.sheet)
            .map_err(|e| from_edit(e, "at"))?;
        env.ws.mark_values();
        env.deleted.borrow_mut().push(self.at.raw.clone());
        Ok(())
    }
}
