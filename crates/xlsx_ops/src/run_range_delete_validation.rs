use crate::*;
use std::rc::Rc;

/// RangeDeleteValidation is range.delete_validation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeDeleteValidation {
    #[tag(
        json = "at",
        doc = "The cells whose data validations go: Budget!A1:D10, or several areas with the sheet once, Budget!A2:A10 C2."
    )]
    pub at: SqrefAddress,
}

/// opRangeDeleteValidation is range.delete_validation's entry in the operation table.
pub(crate) fn op_range_delete_validation() -> OpDef {
    OpDef {
        rules: delete_validation_rules(),
        refuses: vec![
            no("a range that cuts a data validation (one that covers cells inside and outside it)")
                .detail("the validation's range"),
            no("a range with cells of an extension-list (x14) data validation, which is read-only")
                .detail("its range"),
            no("validations that cannot be read").unreadable(),
        ],
        ..new_op::<RangeDeleteValidation>(
            "range.delete_validation",
            "Removes the data validations of one or more areas of a sheet, those that hold markup the tool does not model included. The cells' values are not changed; a range without validations is left as it is.",
        )
    }
}

impl Spec for RangeDeleteValidation {
    /// Run removes every data validation whose areas lie inside at's
    /// (ValidationsInside; one holding markup the tool does not model goes
    /// too), count kept right and an emptied element removed; one crossing
    /// at, or cells of an extension-list (x14) validation in at, is
    /// operation_failed, and a range with none inside is a no-op. Changed:
    /// each area.
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        x14_check(&s, &a.areas)?;
        let (xml, list) = sheet_validations(&s)?;
        let inside = validations_inside(&list.items, &s.name(), &a.areas, true)?;
        if inside.is_empty() {
            return Ok(());
        }
        let out = splice_validations(&xml, &list, &inside, "", "")?;
        s.set_element("dataValidations", &out)?;
        changed_areas(env, a, xlsx_model::Shows::VALIDATIONS);
        Ok(())
    }
}
