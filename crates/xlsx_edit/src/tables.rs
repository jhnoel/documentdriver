use crate::*;
use gostd::path;
use ooxml_ctypes as ctypes;

impl Sheet {
    /// AddTablePart adds a table part holding text in the tables directory
    /// beside the sheet's (tables/tableN.xml, the first free N, as Excel
    /// names them), with its content type override and the sheet's table
    /// relationship, and returns the part and the relationship id.
    pub fn add_table_part(
        &self,
        text: &str,
    ) -> std::result::Result<(String, String), gostd::Error> {
        let (dir, prefix) = self.parts_dir();
        let (n, part) = first_free(&self.w.pkg, |n| {
            path::join(&[&dir, "tables", &format!("table{n}.xml")])
        });
        self.w
            .add_part(&part, text.as_bytes(), ctypes::CT_SPREADSHEETML_TABLE)?;
        let rid = self.add_rel(ctypes::REL_TABLE, &format!("{prefix}tables/table{n}.xml"))?;
        let made = TableMade {
            sheet: self.part_name(),
            rid: rid.clone(),
            part: part.clone(),
        };
        self.w.made.borrow_mut().push(made);
        Ok((part, rid))
    }
}

impl Workspace {
    /// PartRels reports whether part has relationships of its own (a table
    /// linked to a query table has one): an error when its relationships
    /// part cannot be read.
    pub fn part_rels(&self, part: &str) -> std::result::Result<bool, gostd::Error> {
        Ok(!self.pkg.rels(part)?.all().is_empty())
    }

    /// dropEmptyNewRels deletes each relationships part this plan created
    /// that no relationship is left in (a table or comments part added and
    /// deleted again), so that such a plan writes nothing. It runs in
    /// Finish, after the last op: opc keeps a source's relationships as one
    /// object for the whole plan, so an op could not delete the part and
    /// let a later op add to it.
    pub(crate) fn drop_empty_new_rels(&self) -> std::result::Result<(), gostd::Error> {
        let new_rels = self.new_rels.borrow().clone();
        for (name, source) in new_rels {
            if self.pkg.has(&name) && self.pkg.rels(&source)?.all().is_empty() {
                self.delete_part(&name)?;
            }
        }
        Ok(())
    }
}

impl Sheet {
    /// BaseElement returns the top-level element local as the sheet's text
    /// held it before this plan's element edits (Element shows them), and
    /// whether it was there.
    pub fn base_element(&self, local: &str) -> Option<String> {
        let lay = self.lay.borrow().clone()?;
        let occ = lay.element(local);
        if occ.is_empty() {
            return None;
        }
        let base = self.base.borrow();
        Some(
            occ.iter()
                .map(|c| &base[c.start as usize..c.end as usize])
                .collect(),
        )
    }
}
