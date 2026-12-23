use crate::*;
use gostd::ErrorValue;

impl Env {
    /// structural is the glue of the four structural ops (designer-owned):
    /// shift.Apply on the sheet (its real name), its Refused mapped to
    /// operation_failed at "at" with the construct as detail, the sheet's
    /// comments moved with their cells (move_comments), and the report
    /// into the result (changed sheets, then the tables and names the shift
    /// rewrote, deleted address, ref errors).
    pub(crate) fn structural(
        &self,
        sheet_name: &str,
        mut ed: xlsx_formula::Edit,
        deleted: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let Some(sheet) = self.ws.sheet_ref(sheet_name) else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!("the workbook has no sheet {sheet_name}"),
            )
            .into());
        };
        ed.sheet = sheet.name.clone();
        let rep = xlsx_shift::apply(&self.ws, &ed).map_err(|e| {
            let refused = e.with_as(|r: &xlsx_shift::Refused| Rejection {
                code: cli::CODE_OPERATION_FAILED.into(),
                field: "at".into(),
                msg: format!("the edit cannot be made: {}", r.message()),
                detail: r.construct.clone(),
                matches: 0,
            });
            refused.map_or_else(|| from_edit(e, "at"), Rejection::into)
        })?;
        if rep.comments {
            move_comments(self, &self.sheet(&sheet.name, "at")?, &ed)?;
        }
        self.changed_sheet(
            &sheet.name,
            rep.adjusted.get(&sheet.name).copied().unwrap_or(0),
        );
        for (n, adjusted) in &rep.adjusted {
            if *n != sheet.name {
                self.changed_sheet(n, *adjusted);
            }
        }
        // The tables and names the shift rewrote read differently (R1):
        // after the sheets, in read's order.
        for t in &rep.tables {
            self.changed_table(&sheet.name, t);
        }
        for id in &rep.names {
            self.changed_name(id);
        }
        if !deleted.is_empty() {
            self.deleted.borrow_mut().push(deleted.into());
        }
        self.ref_errors.borrow_mut().extend(rep.ref_errors);
        self.shifted.borrow_mut().push(ed);
        Ok(())
    }
}

/// count is an insert's count (default 1).
pub(crate) fn count(c: Option<i64>) -> i64 {
    c.unwrap_or(1)
}
