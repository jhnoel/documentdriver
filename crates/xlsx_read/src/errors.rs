use gostd::Error;

/// invalidDocument is the error for a file that cannot be opened as a
/// workbook at all (doc.go lists the cases).
pub(crate) fn invalid_document(msg: &str, cause: Option<&Error>) -> Error {
    match cause {
        None => cli::Error::new(cli::CODE_INVALID_DOCUMENT, "", msg).into(),
        Some(cause) => cli::because(cli::CODE_INVALID_DOCUMENT, "", msg, cause).into(),
    }
}

/// over_limit is the error of a command whose Book tripped the safety
/// limit err (Book.Err).
pub(crate) fn over_limit(err: Error) -> Error {
    invalid_document("the workbook exceeds a safety limit", Some(&err))
}

/// cannotOpen is the error for a package that cannot be opened, or whose
/// workbook part cannot be found or read: invalid_document whose
/// message is opc's wording (cli.Explain), the same in the four tools
/// (rule R7).
pub(crate) fn cannot_open(err: &Error) -> Error {
    cli::Error {
        cause: Some(err.clone()),
        ..cli::Error::new(cli::CODE_INVALID_DOCUMENT, "", cli::explain(err))
    }
    .into()
}

/// unreadable is the error for a targeted sheet whose part cannot be read.
pub(crate) fn unreadable(path: &str, sheet: &str, cause: Option<&Error>) -> Error {
    let mut e = cli::err!(
        cli::CODE_UNREADABLE_TARGET,
        path,
        "sheet {sheet} cannot be read"
    );
    if let Some(cause) = cause {
        e.detail = cause.to_string();
        e.cause = Some(cause.clone());
    }
    e.into()
}

/// notFound is the error for a sheet, name, table or column the workbook
/// does not have; what is the address as the agent typed it.
pub(crate) fn not_found(path: &str, what: &str) -> Error {
    cli::err!(cli::CODE_NOT_FOUND, path, "the workbook has no {what}").into()
}

/// badAddress maps a model.AddressError (or any address problem) to
/// invalid_operation at path.
pub(crate) fn bad_address(path: &str, err: &Error) -> Error {
    let detail = err
        .with_as::<xlsx_model::AddressError, _>(|ae| ae.reason.clone())
        .unwrap_or_else(|| err.to_string());
    cli::Error {
        detail,
        cause: Some(err.clone()),
        ..cli::Error::new(
            cli::CODE_INVALID_OPERATION,
            path,
            "the address cannot be used",
        )
    }
    .into()
}
