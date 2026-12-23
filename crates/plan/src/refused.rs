//! Why text.replace refuses a match that find reports: the values of
//! not_replaceable, in one table that every format's `help find` prints.

pub const ALTERNATE_CONTENT: &str = "alternate_content";
pub const COMMENT: &str = "comment";
pub const CONTAINER: &str = "container";
pub const CONTENT_CONTROL: &str = "content_control";
pub const DIRECTION: &str = "direction";
pub const DRAWING: &str = "drawing";
pub const EQUATION: &str = "equation";
pub const FIELD: &str = "field";
pub const FORMULA: &str = "formula";
pub const LINE_BREAK: &str = "line_break";
pub const NOT_TEXT: &str = "not_text";
pub const NOTE: &str = "note";
pub const OTHER: &str = "other";
pub const PARAGRAPH_BREAK: &str = "paragraph_break";
pub const PICTURE: &str = "picture";
pub const RICH_TEXT: &str = "rich_text";
pub const RUBY: &str = "ruby";
pub const SHAPE_DATA: &str = "shape_data";
pub const SPEAKER_NOTES: &str = "speaker_notes";
pub const TABLE_HEADER: &str = "table_header";
pub const UNREADABLE: &str = "unreadable";

/// Refused is one value of not_replaceable: its one meaning, and the formats
/// whose find gives it.
pub struct Refused {
    pub why: &'static str,
    pub doc: &'static str,
    pub formats: &'static [&'static str],
}

/// row is an entry of NOT_REPLACEABLE.
const fn row(why: &'static str, formats: &'static [&'static str], doc: &'static str) -> Refused {
    Refused { why, doc, formats }
}

/// NOT_REPLACEABLE are the values of every format, in the order help prints
/// them.
pub const NOT_REPLACEABLE: &[Refused] = &[
    row(FIELD, &["docx", "pptx", "vsdx"], "it touches a field"),
    row(EQUATION, &["docx", "pptx"], "it touches an equation"),
    row(LINE_BREAK, &["pptx", "vsdx"], "it touches a line break"),
    row(
        PARAGRAPH_BREAK,
        &["pptx", "vsdx"],
        "it goes from one paragraph into the next",
    ),
    row(
        RUBY,
        &["docx"],
        "it touches a ruby (text with a reading above it)",
    ),
    row(DRAWING, &["docx"], "it touches a drawing"),
    row(NOTE, &["docx"], "it touches a footnote's or endnote's mark"),
    row(
        COMMENT,
        &["docx"],
        "it crosses the edge of a comment's range",
    ),
    row(CONTENT_CONTROL, &["docx"], "it touches a content control"),
    row(
        DIRECTION,
        &["docx"],
        "it crosses the edge of a text direction",
    ),
    row(
        ALTERNATE_CONTENT,
        &["docx", "pptx"],
        "it touches content stored in several forms (mc:AlternateContent)",
    ),
    row(
        UNREADABLE,
        &["docx"],
        "it touches content no operation edits",
    ),
    row(
        SPEAKER_NOTES,
        &["pptx"],
        "in a slide's notes; slide.set_speaker_notes writes them, and text.replace at \"document\"",
    ),
    row(
        CONTAINER,
        &["vsdx"],
        "the text of a container, a list or a callout",
    ),
    row(PICTURE, &["vsdx"], "the text of a picture"),
    row(OTHER, &["vsdx"], "the text of an object of kind other"),
    row(
        SHAPE_DATA,
        &["vsdx"],
        "the value of a shape data row; prop.set writes it",
    ),
    row(
        FORMULA,
        &["xlsx"],
        "a formula's result, or with --view formulas the formula",
    ),
    row(
        NOT_TEXT,
        &["xlsx"],
        "a number, boolean, date, time or error",
    ),
    row(TABLE_HEADER, &["xlsx"], "in the header row of a table"),
    row(
        RICH_TEXT,
        &["xlsx"],
        "a cell whose text has parts with formats of their own",
    ),
];

/// not_replaceable_help is what a format's `help find` says of
/// not_replaceable: what the key means and the values that format gives, a
/// line each. It ends with a line feed.
pub fn not_replaceable_help(format: &str) -> String {
    let rows = || (NOT_REPLACEABLE.iter()).filter(|r| r.formats.contains(&format));
    let width = rows().map(|r| r.why.len()).max().unwrap_or(0);
    let mut out =
        String::from("A match with not_replaceable is one text.replace refuses, and why:\n");
    for r in rows() {
        crate::hazards::entry(&mut out, 2, r.why, width, r.doc);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value is snake_case and in the table once, and a format's help has
    /// a line for each of its values and for no other.
    #[test]
    fn help_names_the_values_of_a_format() {
        for (i, r) in NOT_REPLACEABLE.iter().enumerate() {
            assert!(r.why.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
            assert!(NOT_REPLACEABLE[..i].iter().all(|o| o.why != r.why));
            assert!(!r.formats.is_empty());
        }
        for format in ["docx", "pptx", "vsdx", "xlsx"] {
            let help = not_replaceable_help(format);
            assert!(help.lines().all(|l| l.len() <= 78), "{help}");
            for r in NOT_REPLACEABLE {
                let named = help.contains(&format!("\n  {} ", r.why));
                assert_eq!(named, r.formats.contains(&format), "{format} {}", r.why);
            }
        }
    }
}
