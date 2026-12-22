use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// addressFlag parses the value of flag (--sheet or --range) with
/// model.ParseRef, the grammar of read's addresses, and keeps it when ok
/// accepts its kind. Any other value is a bad flag value: usage at the
/// flag, exit 2 (contract section 2), with message msg and the grammar's
/// reason as detail. A well-formed address the workbook lacks is left to
/// the reader, which reports not_found.
pub(crate) fn address_flag(p: &cli::Parsed, flag: &str, msg: &str, ok: &mut dyn FnMut(&xlsx_model::Ref) -> bool) -> std::result::Result<xlsx_model::Ref, gostd::Error> {
    todo!()
}

/// sheetFlag checks --sheet for read, find and read --kind comments: the
/// sheet name of a sheet:Name address, or "" when --sheet is absent. Any
/// other value (a bare name, an empty value, a name, table or cell
/// address) is usage at --sheet (addressFlag).
pub(crate) fn sheet_flag(p: &cli::Parsed) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// rangeFlag checks read's --range: any address of read --range's grammar
/// (a sheet-qualified A1 range, name:, table:, table:T/column:C or
/// sheet:), nil when --range is absent. A value outside the grammar
/// (a bare sheet name, a $, an unqualified cell, an empty value) is usage
/// at --range (addressFlag); whether the address resolves to one plain
/// range of the workbook is the reader's to say.
pub(crate) fn range_flag(p: &cli::Parsed) -> std::result::Result<(), gostd::Error> {
    todo!()
}
