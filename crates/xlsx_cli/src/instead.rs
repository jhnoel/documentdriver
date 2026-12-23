/// What to use for each command that other formats have and xlsx has not.
pub(crate) fn instead() -> Vec<(&'static str, String)> {
    vec![
        (
            "diff",
            format!(
                "compare what `{}` shows of each document",
                cli::spell("xlsx", "read <file>")
            ),
        ),
        (
            "media",
            "an .xlsx file is a zip: its images are under xl/media".to_string(),
        ),
        (
            "render",
            "LibreOffice can convert the file to PDF, which shows it drawn".to_string(),
        ),
        (
            "validate",
            format!(
                "the notes of `{}` say what of the file cannot be read",
                cli::spell("xlsx", "read <file>")
            ),
        ),
        (
            "xml",
            format!(
                "`{}` shows values, formulas and formats; the XML is in the parts of the file, which is a zip",
                cli::spell("xlsx", "read <file> <sheet> --detail styles")
            ),
        ),
    ]
}
