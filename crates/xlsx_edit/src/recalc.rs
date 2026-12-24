use crate::*;

impl Workspace {
    /// applyRecalcPolicy is the recalculation policy (docs/design.md, xlsx:
    /// Recalculation policy; owner decision 7 and the formula values policy),
    /// run by Finish after every sheet is flushed (designer-owned):
    ///
    ///   - when the plan changed a value, a formula or a sheet's structure
    ///     (RecalcRequested), calcPr@fullCalcOnLoad="1" is set on the
    ///     workbook: an existing calcPr gains or keeps the attribute (every
    ///     other attribute kept); a missing one is made with Ensure in
    ///     x:CT_Workbook's order. Nothing is written when the input already
    ///     has fullCalcOnLoad="1" (or "true").
    ///   - when a formula cell was added, removed or moved (MarkFormulas),
    ///     the calculation chain is removed: the workbook relationship of type
    ///     ctypes.RelCalcChain, its target part (DeletePart) and the part's
    ///     content-type override. A workbook without one is left alone.
    ///   - nothing else: no <v> is removed or computed, and a plan that marks
    ///     nothing changes nothing here.
    pub(crate) fn apply_recalc_policy(&self) -> gostd::Result<()> {
        if !self.values.get() && !self.formulas.get() {
            return Ok(());
        }
        if self.values.get() && !self.full_calc.get() {
            let h = self.workbook_handle()?;
            let calc_pr = ooxml_edit::Path(vec![sml().name("calcPr")]);
            if h.find(&calc_pr).is_none() {
                self.insert_small(
                    &self.wb,
                    h.elem(0),
                    "x:CT_Workbook",
                    "calcPr",
                    r#"<calcPr fullCalcOnLoad="1"/>"#,
                )?;
            } else {
                h.set_attr(&calc_pr, "fullCalcOnLoad", "1")?;
            }
        }
        if !self.formulas.get() {
            return Ok(());
        }
        let rels = self.pkg.rels(&self.wb)?;
        for (r, target) in &chains(&rels) {
            self.core.declare_part(&rels.name());
            rels.remove(&r.id);
            if target.is_empty() || !self.pkg.has(target) {
                continue;
            }
            self.delete_part(target)?;
            let ct = self.pkg.content_types()?;
            self.core.declare_part(opc::CONTENT_TYPES_NAME);
            ct.remove_override(target);
        }
        Ok(())
    }

    /// recalculated takes the workbook's request to recalculate on open
    /// (calcPr@fullCalcOnLoad) away again, for a caller that wrote every
    /// formula's value; a calcPr with nothing else goes with it.
    pub fn recalculated(&self) -> gostd::Result<()> {
        let h = self.workbook_handle()?;
        let calc_pr = ooxml_edit::Path(vec![sml().name("calcPr")]);
        let Some(n) = h.find(&calc_pr) else {
            return Ok(());
        };
        h.remove_attr(&calc_pr, "fullCalcOnLoad")?;
        if n.attrs().is_empty() && n.first_child().is_none() {
            h.remove(&calc_pr)?;
        }
        Ok(())
    }

    /// chain_removable fails when Finish has to remove the calculation chain
    /// part (as the plan stands) and the content types, which name the part,
    /// cannot be read: opc's error of them.
    pub fn chain_removable(&self) -> gostd::Result<()> {
        if !self.formulas.get() {
            return Ok(());
        }
        let Err(err) = self.pkg.registers_types() else {
            return Ok(());
        };
        let rels = self.pkg.rels(&self.wb)?;
        let held = |target: &str| !target.is_empty() && self.pkg.has(target);
        match chains(&rels).iter().any(|(_, target)| held(target)) {
            true => Err(err),
            false => Ok(()),
        }
    }
}

/// chains are the relationships of rels to a calculation chain, each with the
/// part it names, "" for one outside the package.
fn chains(rels: &opc::Rels) -> Vec<(opc::Relationship, String)> {
    // ctypes::is: Strict files use the purl.oclc.org type.
    let mut chains = rels.all();
    chains.retain(|r| ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_CALC_CHAIN));
    let target = |r: &opc::Relationship| match r.external() {
        true => String::new(),
        false => rels.target_part(r).unwrap_or_default(),
    };
    let with_target = |r: opc::Relationship| {
        let target = target(&r);
        (r, target)
    };
    chains.into_iter().map(with_target).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::tests::open_book;
    use std::rc::Rc;

    const CHAIN: &str = r#"<c r="B1" i="1"/>"#;

    fn finished(
        calc_pr: &str,
        chain: &str,
        edit: fn(&Sheet) -> gostd::Result<()>,
    ) -> Rc<Workspace> {
        let data = r#"<sheetData><row r="1"><c r="A1"><v>2</v></c><c r="B1"><f>A1*2</f><v>4</v></c></row></sheetData>"#;
        let w = open_book("", data, calc_pr, chain);
        edit(&w.sheet("S").unwrap()).unwrap();
        w.finish().unwrap();
        w
    }

    fn workbook(w: &Workspace) -> String {
        w.part_text("/xl/workbook.xml").unwrap()
    }

    #[test]
    fn recalc_policy() {
        // A value edit: fullCalcOnLoad, the calcChain kept.
        let w = finished(r#"<calcPr calcId="191029"/>"#, CHAIN, |s| {
            s.set_cell(1, 1, r#"<c r="A1"><v>7</v></c>"#)
        });
        assert!(workbook(&w).contains(r#"<calcPr calcId="191029" fullCalcOnLoad="1"/>"#));
        assert!(w.package().has("/xl/calcChain.xml"));
        // A formula edit: the calcChain, its relationship and override go;
        // a missing calcPr is made.
        let w = finished("", CHAIN, |s| {
            s.set_cell(1, 3, r#"<c r="C1"><f>A1+1</f></c>"#)
        });
        assert!(!w.package().has("/xl/calcChain.xml"));
        assert!(
            w.package()
                .rels(&w.workbook_part())
                .unwrap()
                .all()
                .iter()
                .all(|r| !r.type_.ends_with("/calcChain"))
        );
        assert!(
            w.package()
                .content_types()
                .unwrap()
                .override_("/xl/calcChain.xml")
                .is_none()
        );
        assert!(workbook(&w).contains(r#"<calcPr fullCalcOnLoad="1"/></workbook>"#));
    }

    #[test]
    fn recalc_policy_no_op() {
        // An edit that changes no value marks nothing.
        let w = finished(r#"<calcPr calcId="191029"/>"#, CHAIN, |s| {
            s.set_cell_style(1, 1, 0)
        });
        assert!(w.package().changed_parts().unwrap().is_empty());
        // fullCalcOnLoad already set: nothing written to the workbook.
        let w = finished(r#"<calcPr fullCalcOnLoad="1"/>"#, "", |s| {
            s.set_cell(1, 1, r#"<c r="A1"><v>7</v></c>"#)
        });
        assert_eq!(w.package().changed_parts().unwrap().len(), 1);
    }
}
