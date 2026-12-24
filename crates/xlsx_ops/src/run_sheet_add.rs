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
        doc = "A name for the new sheet; later operations write $name for it, and $name!B2 for its cells."
    )]
    pub as_: Option<String>,
    #[tag(
        json = "to",
        doc = "The sheet the new one goes next to, with position; left out, the new sheet is the last."
    )]
    pub to: Option<SheetAddress>,
    #[tag(
        json = "position",
        doc = "Before or after to; given with to only.",
        enum_ = "before,after"
    )]
    pub position: Option<Position>,
}

/// opSheetAdd is sheet.add's entry in the operation table.
pub(crate) fn op_sheet_add() -> OpDef {
    OpDef {
        rules: sheet_add_rules(),
        refuses: vec![
            no("a name another sheet has, ignoring case").at("name"),
            no("a to naming no sheet")
                .code(cli::CODE_NOT_FOUND)
                .at("to"),
            CONTENT_TYPES,
        ],
        ..new_op::<SheetAdd>(
            "sheet.add",
            "Adds an empty worksheet after the last sheet, or before or after to.",
        )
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
    /// one), then ReloadBook. With to the entry is moved beside that sheet's
    /// (not_found at to when there is none), and a 3-D span that now covers
    /// it goes stale, as for sheet.duplicate. Created: "sheet:Name". Changed: the sheet.
    fn run(&self, env: &Rc<Env>) -> Result<()> {
        if env.ws.sheet_ref(&self.name).is_some() {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "name",
                format!("sheet {} already exists", q(&self.name)),
            )
            .into());
        }
        let place = place_of(env, &self.to, &self.position)?;
        let before = env.ws.order();
        let ref_ = env.ws.add_sheet(&self.name).map_err(|e| from_edit(e, ""))?;
        if let Some(place) = place {
            place.put(env, ref_.index, &before, "to")?;
        }
        env.created.replace(xlsx_model::sheet_id(&ref_.name));
        env.changed_sheet(&ref_.name, 0);
        Ok(())
    }
}
