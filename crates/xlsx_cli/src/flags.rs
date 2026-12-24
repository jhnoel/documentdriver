use crate::read_input;
use gostd::Result;
use std::rc::Rc;
use xlsx_model::{AddressError, Ref};

/// addressFlag parses the value of flag (--sheet or --range) with
/// model.ParseRef, the grammar of read's addresses, and keeps it when ok
/// accepts its kind. Any other value is a bad flag value: usage at the
/// flag, exit 2 (contract section 2), with message msg and the grammar's
/// reason as detail and the sheets of the file as hint. A well-formed address the workbook lacks is left to
/// the reader, which reports not_found.
pub(crate) fn address_flag(
    p: &cli::Parsed,
    flag: &str,
    msg: &str,
    ok: impl Fn(&Ref) -> bool,
) -> Result<Ref> {
    let mut e = cli::err!(cli::CODE_USAGE, format!("--{flag}"), "{msg}");
    match xlsx_model::parse_ref(p.get(flag)) {
        Ok(r) if ok(&r) => return Ok(r),
        Ok(_) => {}
        Err(err) => {
            if let Some(reason) = err.with_as(|a: &AddressError| a.reason.clone()) {
                e.detail = reason;
            }
            if let Some(form) = xlsx_model::quoted_form(p.get(flag)) {
                return Err(e.with_hint(format!("write {form}")).into());
            }
        }
    }
    Err(sheets_hint(p, e))
}

/// Gives err, the error of a command line that names no sheet or names one
/// wrongly, a hint that lists those of the file, when it can be read.
pub(crate) fn sheets_hint(p: &cli::Parsed, err: cli::Error) -> gostd::Error {
    let input = read_input(p).ok().map(Rc::new);
    match input.and_then(|input| xlsx_read::exist(&input)) {
        Some(have) => err.with_hint(have).into(),
        None => err.into(),
    }
}

/// Gives err, the error of a command on the workbook p names, a hint that
/// says what there is in place of what is not found. value returns what
/// the command line or the plan has at a path.
pub(crate) fn with_there(
    p: &cli::Parsed,
    err: gostd::Error,
    value: impl Fn(&str) -> Option<String>,
) -> gostd::Error {
    cli::with_existing(err, value, |_, address| {
        let input = read_input(p).ok().map(Rc::new)?;
        xlsx_read::there(&input, address)
    })
}

/// with_there for an error at a flag.
pub(crate) fn with_there_at_flag(p: &cli::Parsed, err: gostd::Error) -> gostd::Error {
    let value = |path: &str| path.strip_prefix("--").map(|flag| p.get(flag).to_string());
    with_there(p, err, value)
}

/// sheetFlag checks --sheet for read, find and read --kind comments: the
/// sheet name of a sheet:Name address or of the bare name, or "" when
/// --sheet is absent. A value with ":" or "!" that is no sheet address (a
/// name, table or cell address), and an empty one, are usage at --sheet
/// (addressFlag).
pub(crate) fn sheet_flag(p: &cli::Parsed) -> Result<String> {
    if !p.has("sheet") {
        return Ok(String::new());
    }
    if let Some(name) = xlsx_model::sheet_written(p.get("sheet")) {
        return Ok(name);
    }
    let msg = "--sheet takes a sheet address: sheet:Budget";
    address_flag(p, "sheet", msg, |r| r.kind == xlsx_model::REF_SHEET).map(|r| r.sheet)
}

/// The address of the sheet sheet_flag returned, "" for none.
pub(crate) fn sheet_address(name: &str) -> String {
    if name.is_empty() {
        return String::new();
    }
    xlsx_model::sheet_id(name)
}

/// The flag read's argument after the file stands for: --sheet for a
/// sheet's name or address, --range for any other address.
pub(crate) fn place_flag(arg: &str) -> &'static str {
    if arg.contains([':', '!']) && !arg.starts_with("sheet:") {
        "range"
    } else {
        "sheet"
    }
}

/// rangeFlag checks read's --range: any address of read --range's grammar
/// (a sheet-qualified A1 range, name:, table:, table:T/column:C or
/// sheet:), nil when --range is absent. A value outside the grammar
/// (a bare sheet name, a $, an unqualified cell, an empty value) is usage
/// at --range (addressFlag); whether the address resolves to one plain
/// range of the workbook is the reader's to say.
pub(crate) fn range_flag(p: &cli::Parsed) -> Result<()> {
    if p.has("range") {
        address_flag(
            p,
            "range",
            "--range takes a range address: Budget!A1:D10",
            |_| true,
        )?;
    }
    Ok(())
}
