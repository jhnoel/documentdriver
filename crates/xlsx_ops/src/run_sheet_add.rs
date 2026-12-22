use crate::*;
use gostd::Result;
use gostd::fmt::q;
use std::rc::Rc;

/// SheetAdd is sheet.add.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SheetAdd {
    #[tag(
        json = "name",
        doc = "The new sheet's name: 1 to 31 characters, none of : \\ / ? * [ ], not starting or ending with an apostrophe, not History."
    )]
    pub name: String,
    #[tag(
        json = "as",
        doc = "A name for the new sheet; later operations write $name for it."
    )]
    pub as_: Option<String>,
}

/// opSheetAdd is sheet.add's entry in the operation table.
pub(crate) fn op_sheet_add() -> OpDef {
    OpDef {
        rules: sheet_add_rules(),
        ..new_op::<SheetAdd>("sheet.add", "Adds an empty worksheet after the last sheet.")
    }
}

impl Spec for SheetAdd {
    /// Run (chunk G11): a sheet whose name equals an existing one ignoring
    /// case is operation_failed (path name). It adds the part
    /// worksheets/sheetN.xml beside the workbook part (/xl/worksheets/ for
    /// /xl/workbook.xml; the first free N) with a blank worksheet
    /// in the workbook's namespace (Transitional or Strict, as the workbook
    /// part), its content-type override (ctypes.CTSpreadsheetmlWorksheet),
    /// a workbook relationship (ctypes.RelWorksheet, Rels.Add) and
    /// <sheet name sheetId r:id> appended to sheets (sheetId the largest plus
    /// one), then ReloadBook. Created: "sheet:Name". Changed: the sheet.
    fn run(&self, env: &Rc<Env>) -> Result<()> {
        if env.ws.sheet_ref(&self.name).is_some() {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "name",
                format!("sheet {} already exists", q(&self.name)),
            )
            .into());
        }
        let ref_ = env.ws.add_sheet(&self.name).map_err(|e| from_edit(e, ""))?;
        env.created.replace(xlsx_model::sheet_id(&ref_.name));
        env.changed_sheet(&ref_.name, 0);
        Ok(())
    }
}
