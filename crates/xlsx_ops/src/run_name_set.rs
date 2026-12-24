use crate::*;
use std::rc::Rc;

/// NameSet is name.set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct NameSet {
    #[tag(json = "at", doc = "The name: name:Tax_Rate or name:Budget!Local.")]
    pub at: NameAddress,
    #[tag(
        json = "refers_to",
        doc = "What it refers to, as a formula. The = may be left out.",
        chars = "xml"
    )]
    pub refers_to: String,
}

impl Spec for NameSet {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        NameSet::run(self, env)
    }

    fn respell(&mut self) {
        respell_formula(&mut self.refers_to);
    }
}

/// opNameSet is name.set's entry in the operation table.
pub(crate) fn op_name_set() -> OpDef {
    let op = new_op::<NameSet>("name.set", "Changes what a defined name refers to.");
    OpDef {
        rules: name_set_rules(),
        ..op
    }
}

impl NameSet {
    /// Run (chunk G14): not_found for the name; it replaces the
    /// definedName's text with the stored formula, keeping its attributes,
    /// and marks values. Changed: the name.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let Some(body) = self.refers_to.strip_prefix('=').filter(|b| !b.is_empty()) else {
            gostd::bail!("invalid refers_to formula");
        };
        let stored = xlsx_formula::store(body)
            .map_err(|e| gostd::errorf!(wrap e; "store refers_to formula: {e}"))?;
        env.ws
            .set_defined_name(&self.at.name, &self.at.sheet, &stored)
            .map_err(|e| from_edit(e, "at"))?;
        env.ws.mark_values();
        env.changed_name(&self.at.raw);
        Ok(())
    }
}
