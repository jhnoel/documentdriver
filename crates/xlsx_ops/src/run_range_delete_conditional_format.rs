use crate::*;
use std::rc::Rc;

/// RangeDeleteConditionalFormat is range.delete_conditional_format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeDeleteConditionalFormat {
    #[tag(
        json = "at",
        doc = "The cells whose conditional formats go: Budget!A1:D10, or several areas with the sheet once, Budget!B2:B20 D2."
    )]
    pub at: SqrefAddress,
}

/// opRangeDeleteConditionalFormat is range.delete_conditional_format's
/// entry in the operation table.
pub(crate) fn op_range_delete_conditional_format() -> OpDef {
    OpDef {
        rules: delete_cond_format_rules(),
        refuses: vec![
        no("a range that cuts a conditional format (one that covers cells inside and outside it)").detail("the conditional format's range"),
        no("a range with cells of an extension-list (x14) conditional format, which is read-only").detail("its range"),
        no("a pivot table's conditional format").detail("its range"),
        no("conditional formats that cannot be read").unreadable(),
    ],
        ..new_op::<RangeDeleteConditionalFormat>(
            "range.delete_conditional_format",
            "Removes the conditional formats of one or more areas of a sheet, read-only ones (color scales, data bars, icon sets) included. Cell values and cell formats are not changed; a range without conditional formats is left as it is.",
        )
    }
}

impl Spec for RangeDeleteConditionalFormat {
    /// Run removes every conditional format whose areas lie inside at's
    /// (CondFormatsInside; read-only rules and markup the tool does not model
    /// go too); one crossing at, a pivot table's, or cells of an
    /// extension-list (x14) conditional format in at are operation_failed,
    /// and a range with none inside is a no-op. The dxfs entries the rules
    /// named stay (other formats may name them). Changed: each area.
    fn run(&self, env: &Rc<Env>) -> gostd::Result<()> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        x14_check_of(
            &s,
            &a.areas,
            xlsx_sheet::x14_conditional_format_sqrefs,
            "conditional format",
        )?;
        let (xml, blocks) = sheet_cond_formats(&s)?;
        let inside = cond_formats_inside(&blocks, &s.name(), &a.areas, true)?;
        if inside.is_empty() {
            return Ok(());
        }
        let out = splice_cond_formats(&xml, &blocks, &inside, "")?;
        s.set_element("conditionalFormatting", &out)?;
        changed_areas(env, a, xlsx_model::Shows::CONDITIONAL_FORMATS);
        Ok(())
    }
}
