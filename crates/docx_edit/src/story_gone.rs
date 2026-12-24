use crate::unused::{is_type, mark_referenced, rels_source};
use crate::*;
use ooxml_ctypes::{REL_FOOTER, REL_HEADER};
use std::collections::HashMap;

impl Workspace {
    /// release_story records that a section stopped naming the header or
    /// footer with relationship id, whose part goes at the end of the plan
    /// when no section names it then (drop_released).
    pub fn release_story(&self, id: &str) {
        self.released.borrow_mut().insert(id.into());
    }

    /// drop_released removes the relationships of the headers and footers
    /// that sections stopped naming and none names again, and the parts only
    /// they led to. A package whose content types cannot be read keeps the
    /// part, which no section shows.
    pub(crate) fn drop_released(&self) -> gostd::Result<()> {
        let mut ids: HashMap<String, bool> = self
            .released
            .take()
            .into_iter()
            .map(|id| (id, false))
            .collect();
        if ids.is_empty() || self.pkg.registers_types().is_err() {
            return Ok(());
        }
        mark_referenced(self.tree(&self.doc)?.node(), &mut ids);
        let rels = self.pkg.rels(&self.doc)?;
        for rel in rels.all() {
            if ids.get(&rel.id) != Some(&false) || !is_type(&rel.type_, &[REL_HEADER, REL_FOOTER]) {
                continue;
            }
            self.core.declare_part(&opc::rels_name(&self.doc));
            rels.remove(&rel.id);
            if let Ok(target) = rels.target_part(&rel)
                && !rel.external()
                && self.leads_nowhere(&target)
            {
                self.drop_part(&target, &|t| Ok(self.leads_nowhere(t)))?;
            }
        }
        Ok(())
    }

    /// leads_nowhere reports whether the package holds part name and no
    /// relationship of it leads there. Relationships that cannot be read may
    /// lead there.
    fn leads_nowhere(&self, name: &str) -> bool {
        let key = plan::part_key(name);
        let leads = |rels: &str| {
            let source = rels_source(rels);
            if source.is_empty() {
                return rels != "/_rels/.rels" && rels != "_rels/.rels";
            }
            let Ok(rels) = self.pkg.rels(&source) else {
                return true;
            };
            rels.all().iter().filter(|rel| !rel.external()).any(|rel| {
                rels.target_part(rel)
                    .is_ok_and(|t| plan::part_key(&t) == key)
            })
        };
        let names = self.pkg.names();
        self.pkg.has(name)
            && !names
                .iter()
                .any(|n| plan::part_key(n).ends_with(".rels") && leads(n))
    }
}
