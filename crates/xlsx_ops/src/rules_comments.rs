use crate::*;

/// checkCommentText refuses a text longer than model.MaxText UTF-16
/// units (Excel's limit on a cell's text): invalid_operation at text. It is
/// checked when the op runs, so that help does not print a
/// 32,768-character example. Characters XML cannot carry are stored with
/// the _xHHHH_ escape.
pub(crate) fn check_comment_text(s: &str) -> std::result::Result<(), gostd::Error> {
    let max = xlsx_model::MAX_TEXT;
    if s.len() as i64 > max && s.encode_utf16().count() as i64 > max {
        return Err(refuse(
            cli::CODE_INVALID_OPERATION,
            "text",
            format!("text must be at most {max} UTF-16 units"),
        )
        .into());
    }
    Ok(())
}
