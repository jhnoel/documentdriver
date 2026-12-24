//! The layout of the lists docx's help pages print.

/// WIDTH is the longest line of the page.
pub(crate) const WIDTH: usize = 79;

/// COLUMN is where a row's text starts.
const COLUMN: usize = 28;

/// section starts a list under title.
pub(crate) fn section(out: &mut String, title: &str) {
    out.push('\n');
    fill(out, "", 0, title);
}

/// row adds one row of a list: a name, and its text beside it.
pub(crate) fn row(out: &mut String, name: &str, text: &str) {
    let mut line = format!("  {name}");
    if line.len() + 1 >= COLUMN {
        out.push_str(&line);
        out.push('\n');
        line.clear();
    }
    let pad = COLUMN - line.len();
    line.extend(std::iter::repeat_n(' ', pad));
    fill(out, &line, COLUMN, text);
}

/// fill adds text after start, broken at spaces before WIDTH, each
/// further line indented by indent.
pub(crate) fn fill(out: &mut String, start: &str, indent: usize, text: &str) {
    let mut line = start.to_string();
    let mut empty = true;
    for word in text.split(' ') {
        if !empty && line.chars().count() + 1 + word.chars().count() > WIDTH {
            out.push_str(&line);
            out.push('\n');
            line = " ".repeat(indent);
            empty = true;
        }
        if !empty {
            line.push(' ');
        }
        line.push_str(word);
        empty = false;
    }
    out.push_str(&line);
    out.push('\n');
}
