use crate::*;

/// The rule both comment.add and comment.set put on a comment's text; op is
/// the operation's name.
pub(crate) fn comment_text_rule<T: Spec>(op: &str, text: impl Fn(&T) -> &str + 'static) -> Rule {
    let max = xlsx_model::MAX_TEXT;
    rule(
        "text is at most 32,767 UTF-16 units",
        "text",
        move |o: &T| {
            let s = text(o);
            s.len() as i64 > max && s.encode_utf16().count() as i64 > max
        },
        &format!(
            r#"{{"op":"{op}","at":"Budget!B2","text":"{}"}}"#,
            "x".repeat(max as usize + 1)
        ),
    )
}
