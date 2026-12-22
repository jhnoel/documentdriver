/// NameID is the unit id of a defined name: "name:Tax" for workbook scope
/// (sheet ""), "name:Budget!Local" or "name:'Q1 Budget'!Local" for a name
/// scoped to a sheet (the sheet quoted as formula.SheetPrefix quotes it).
/// ParseRef parses it back.
pub fn name_id(sheet: &str, name: &str) -> String {
    if sheet.is_empty() {
        return format!("name:{name}");
    }
    format!("name:{}{name}", xlsx_formula::sheet_prefix(sheet, ""))
}

/// TableID is the address of a table: "table:Sales".
pub fn table_id(name: &str) -> String {
    format!("table:{name}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    #[test]
    fn name_ids_read_back() {
        for (sheet, name, want) in [
            ("", "Tax", "name:Tax"),
            ("Budget", "Local", "name:Budget!Local"),
            ("Bob's", "Local", "name:'Bob''s'!Local"),
        ] {
            let got = name_id(sheet, name);
            assert_eq!(got, want);
            let r = parse_ref(&got).unwrap();
            assert_eq!((r.sheet.as_str(), r.name.as_str()), (sheet, name));
        }
    }
}
