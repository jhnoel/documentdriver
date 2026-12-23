use crate::*;

/// The hint of a command line that names no sheet, or none there is: the
/// sheets of the workbook input. It is None for one that cannot be read.
pub fn exist(input: &(impl opc::Input + ?Sized)) -> Option<String> {
    let b = open_book(&input.shared(), &Options::default()).ok()?;
    let ids: Vec<String> = (b.sheets.iter())
        .map(|sheet| xlsx_model::sheet_id(&sheet.name))
        .collect();
    b.close();
    Some(cli::exist("sheets", &ids))
}

/// The hint of an address that names nothing in the workbook input: its
/// sheets, defined names or tables, or the columns of the table named.
/// None for one that names something, or is no address.
pub fn there(input: &(impl opc::Input + ?Sized), address: &str) -> Option<String> {
    let sheet = || xlsx_model::parse_ref(&xlsx_model::sheet_id(address)).ok();
    let a = xlsx_model::parse_ref(address).ok().or_else(sheet)?;
    let b = open_book(&input.shared(), &Options::default()).ok()?;
    let hint = b.there(&a);
    b.close();
    hint
}

impl Book {
    /// there for the address a of the open book.
    fn there(&self, a: &xlsx_model::Ref) -> Option<String> {
        if !a.sheet.is_empty() && self.sheet(&a.sheet).is_none() {
            let sheets = self.sheets.iter().map(|s| xlsx_model::sheet_id(&s.name));
            return Some(cli::exist("sheets", &sheets.collect::<Vec<_>>()));
        }
        match a.kind {
            xlsx_model::REF_NAME => {
                let scope = |n: &DefinedName| {
                    let sheet = usize::try_from(n.local)
                        .ok()
                        .and_then(|i| self.sheets.get(i));
                    sheet.map_or("", |s| s.name.as_str()).to_string()
                };
                let names = self.names.iter().filter(|n| !n.hidden);
                let ids: Vec<String> = names
                    .map(|n| xlsx_model::name_id(&scope(n), &n.name))
                    .collect();
                Some(cli::exist("names", &ids))
            }
            xlsx_model::REF_TABLE | xlsx_model::REF_TABLE_COLUMN => {
                if let Some(t) = self.table(&a.name) {
                    return Some(cli::exist_in(
                        &format!("table {}", t.name),
                        "columns",
                        &t.columns,
                    ));
                }
                let tables = self.sheets.iter().flat_map(|s| self.tables(Some(s)));
                let ids: Vec<String> = tables.map(|t| xlsx_model::table_id(&t.name)).collect();
                Some(cli::exist("tables", &ids))
            }
            _ => None,
        }
    }
}
