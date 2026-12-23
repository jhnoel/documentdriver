/// What to use for each command that other formats have and docx has not.
pub(crate) fn instead() -> Vec<(&'static str, String)> {
    vec![
        (
            "media",
            format!(
                "`{}` lists the images and their parts in the file, which is a zip",
                cli::spell("docx", "read <file> --kind assets")
            ),
        ),
        (
            "render",
            "LibreOffice can convert the file to PDF, which shows it drawn".to_string(),
        ),
    ]
}
