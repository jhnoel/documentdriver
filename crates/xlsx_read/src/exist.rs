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
