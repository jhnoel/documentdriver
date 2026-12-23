use crate::*;
use gostd::strings::equal_fold;
use xlsx_sml::main_child;

/// FilterDatabase is the built-in defined name Excel keeps beside a
/// sheet's filter, scoped to the sheet and hidden: its text is the
/// filter's range ('Sheet 1'!$A$1:$C$10).
pub const FILTER_DATABASE: &str = "_xlnm._FilterDatabase";

impl Workspace {
    /// SetFilterDatabase makes the FilterDatabase names scoped to sheet (by
    /// name, ignoring case) hold text: each one's stored formula is
    /// replaced (its other attributes kept), or, when the sheet has none,
    /// one is added as Excel writes it (name, localSheetId, hidden="1"),
    /// after the last name. It reports whether anything changed; a sheet the
    /// workbook does not have is ErrNotFound.
    pub fn set_filter_database(
        &self,
        sheet: &str,
        text: &str,
    ) -> std::result::Result<bool, gostd::Error> {
        let r = self
            .sheet_ref(sheet)
            .ok_or_else(|| not_in_book("sheet", sheet))?;
        let root = self.names_root()?;
        let (mut changed, mut found) = (false, false);
        if let Some(c) = main_child(root, "definedNames") {
            let nsheets = self.sheets.borrow().len() as i64;
            let entries = xlsx_sml::defined_names(c, nsheets);
            for (e, n) in defined_name_els(c).into_iter().zip(entries) {
                if n.local != r.index || !equal_fold(&n.name, FILTER_DATABASE) {
                    continue;
                }
                found = true;
                if n.text == text {
                    continue;
                }
                self.workbook_handle()?.set_text(e, text)?;
                changed = true;
            }
        }
        if found {
            return Ok(changed);
        }
        self.add_defined_name_(FILTER_DATABASE, &r.name, text, true)?;
        Ok(true)
    }
}
