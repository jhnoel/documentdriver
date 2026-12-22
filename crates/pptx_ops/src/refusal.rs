
/// refuseAt places err, an operation's failure, at the plan field it is
/// about (at, to, at[1], from_glue, ...), relative to the operation, with
/// the message in the plan's terms: addr (the object's address as a plan
/// writes it, slide3/s17), when given, then err. What is already placed
/// keeps its own code and path: an error the operation classified (a
/// *cli.Error), and the kinds the edit result classifies by type (an
/// ambiguous or out-of-range text match, a value outside what its type
/// allows, a value of the target that cannot be read, which is at at).
/// An address that names nothing is not_found at field; anything else
/// is operation_failed there. Use it as `.map_err(|e| refuse_at(f, a, e))`.
pub(crate) fn refuse_at(field: &str, addr: &str, err: gostd::Error) -> gostd::Error {
    if err.find::<cli::Error>().is_some()
        || err.find::<pptx_ops_text::ManyError>().is_some()
        || err.find::<pptx_ops_text::RangeError>().is_some()
        || err.is(&pptx_ops_prop::err_not_derived())
        || err.is(&pptx_ops_text::err_no_match())
    {
        return err;
    }
    let mut code = cli::CODE_OPERATION_FAILED;
    if err.is(&pptx_ops_edit::err_no_object()) || err.is(&pptx_ops_edit::err_bad_address()) {
        code = cli::CODE_NOT_FOUND;
    }
    let mut msg = err.to_string();
    if !addr.is_empty() {
        msg = format!("{addr}: {msg}");
    }
    let mut e = cli::Error::new(code, field, msg);
    e.cause = Some(err);
    e.into()
}
