use crate::*;

/// comment.add's rules. An author is a non-empty text without control
/// characters (linkText). A comment's text is any text of at most
/// model.MaxText UTF-16 units (Excel's limit on a cell's text; checked
/// when the op runs, checkCommentText, so that help does not print a
/// 32,768-character example); characters XML cannot carry are stored with
/// the _xHHHH_ escape.
pub(crate) fn add_comment_rules() -> Vec<Rule> {
    vec![rule(
        "author must be a non-empty text without control characters",
        "author",
        |o: &CommentAdd| !link_text(&o.author),
        r#"{"op":"comment.add","at":"Budget!A1","text":"Check","author":""}"#,
    )]
}

/// checkCommentText refuses a text longer than model.MaxText UTF-16
/// units: invalid_operation at text.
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
