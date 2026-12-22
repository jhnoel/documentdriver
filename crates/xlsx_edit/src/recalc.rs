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
                self.insert_small(&self.wb, h.elem(0), "x:CT_Workbook", "calcPr", r#"<calcPr fullCalcOnLoad="1"/>"#)?;
            } else {
                h.set_attr(&calc_pr, "fullCalcOnLoad", "1")?;
            }
        }
        if !self.formulas.get() {
            return Ok(());
        }
        let rels = self.pkg.rels(&self.wb)?;
        // ctypes::is: Strict files use the purl.oclc.org type.
        let mut chains = rels.all();
        chains.retain(|r| ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_CALC_CHAIN));
        for r in &chains {
            let target = if r.external() { String::new() } else { rels.target_part(r).unwrap_or_default() };
            self.core.declare_part(&rels.name());
            rels.remove(&r.id);
            if target.is_empty() || !self.pkg.has(&target) {
                continue;
            }
            self.delete_part(&target)?;
            let ct = self.pkg.content_types()?;
            self.core.declare_part(opc::CONTENT_TYPES_NAME);
            ct.remove_override(&target);
        }
        Ok(())
    }
}
