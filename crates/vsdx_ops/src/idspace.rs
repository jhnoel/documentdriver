/// idSpaceError returns err as the refusal of an op that needs a new
/// shape ID on page when the page has none left (edit.ErrIDSpace):
/// operation_failed at at, naming the page. Any other err is returned
/// unchanged.
pub(crate) fn id_space_error(
    err: &gostd::Error,
    page: &str,
) -> std::result::Result<(), gostd::Error> {
    if err.is(&vsdx_edit::err_id_space()) {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, "at", "{page} has no shape ID left for a new shape: a shape on it already holds the largest ID, 4294967295").into());
    }
    Err(err.clone())
}
