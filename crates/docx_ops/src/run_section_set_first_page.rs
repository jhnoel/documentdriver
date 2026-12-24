use crate::*;
use std::rc::Rc;

/// SetFirstPageMode is section.set_first_page (docxdriver's set_first_page_mode).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetFirstPageMode {
    #[tag(
        json = "at",
        doc = "The section: section:0A1B2C3D as read shows it, section:final (the last), section:2 (counting from 1) or section:$name. Left out: section 1.",
        default_ = "null"
    )]
    pub at: Option<SectionAddress>,
    #[tag(
        json = "enabled",
        doc = "Whether the section's first page has its own header and footer (w:titlePg)."
    )]
    pub enabled: bool,
}

impl Sectioned for SetFirstPageMode {}

impl Spec for SetFirstPageMode {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opSectionSetFirstPage is section.set_first_page's entry in the operation table.
pub(crate) fn op_section_set_first_page() -> OpDef {
    OpDef {
        name: "section.set_first_page".into(),
        new: Some(Rc::new(|| Box::new(SetFirstPageMode::default()))),
        rules: section_rules::<SetFirstPageMode>(
            r#"{"op":"section.set_first_page","at":"section:0","enabled":true}"#,
        ),
        track_guards: vec!["a pending section property change by another author".into()],
        direct_guards: vec!["a pending section property change".into()],
        ..Default::default()
    }
}

impl SetFirstPageMode {
    /// Run turns the section's distinct first page (w:titlePg) on or off
    /// (layout.rs set_first_page_mode): w:val 1 or 0 on its w:titlePg (a
    /// w:titlePg this plan made is removed instead of turned off),
    /// recorded in a w:sectPrChange in track mode. A section already so
    /// writes nothing; one with a pending property change is refused as
    /// section.set_layout refuses it.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let mut s = env.section(self.at.as_ref())?;
        s.guard_change(true)?;
        let mut current = false;
        if let Some(t) = s.sect.and_then(|sect| docx_model::child_w(sect, "titlePg")) {
            let v = docx_model::attr_or(t, "val");
            current = v != "0" && v != "false" && v != "off";
            // Asked for now: a header or footer delete leaves it.
            env.work().clear_implied(t);
        }
        if current == self.enabled {
            return Ok(());
        }
        let val = if self.enabled { "1" } else { "0" };
        s.change(&mut |h, sect| {
            if let Some(t) = docx_model::child_w(sect, "titlePg").filter(|_| !self.enabled) {
                // A w:titlePg this plan made goes again, rather than
                // staying as w:val 0: turning it on and off is a no-op.
                if !env.in_input(env.work().document_part(), t)? {
                    return h.remove_node(t);
                }
            }
            let t = h.ensure_in(sect, &docx_edit::w("titlePg"))?;
            set_w(h, t, "val", val)
        })?;
        Ok(())
    }
}
