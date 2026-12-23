/// What to use for each command that other formats have and vsdx has not.
pub(crate) fn instead() -> Vec<(&'static str, String)> {
    vec![
        (
            "diff",
            format!(
                "compare what `{}` shows of each document",
                cli::spell("vsdx", "read <file>")
            ),
        ),
        (
            "validate",
            format!(
                "the notes of `{}` say what of the file cannot be read",
                cli::spell("vsdx", "read <file>")
            ),
        ),
    ]
}
