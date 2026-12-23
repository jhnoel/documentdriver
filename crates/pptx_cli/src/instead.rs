/// What to use for each command that other formats have and pptx has not.
pub(crate) fn instead() -> Vec<(&'static str, String)> {
    vec![
        (
            "diff",
            format!(
                "compare what `{}` shows of each document",
                cli::spell("pptx", "read <file>")
            ),
        ),
        (
            "media",
            "a .pptx file is a zip: its images are under ppt/media".to_string(),
        ),
        (
            "validate",
            format!(
                "the notes of `{}` say what of the file cannot be read",
                cli::spell("pptx", "read <file>")
            ),
        ),
    ]
}
