//! The pieces of Python source: identifiers, class names, string literals,
//! Literal types and docstrings.
use crate::*;

/// Python's reserved words, 3.8 to 3.14.
const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Returns the Python name of a wire name: '.' and '-' become '_', and a
/// reserved word gets a trailing underscore.
pub fn ident(wire: &str) -> Result<String> {
    let mut name = wire.replace(['.', '-'], "_");
    if KEYWORDS.contains(&name.as_str()) {
        name.push('_');
    }
    let word = name.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric());
    if !word || name.is_empty() || name.as_bytes()[0].is_ascii_digit() {
        return Err(format!("{wire:?} gives no Python identifier"));
    }
    Ok(name)
}

/// Returns s, whose first character is ASCII, with that in upper case.
pub fn title(s: &str) -> String {
    s.get(..1).map_or_else(String::new, str::to_ascii_uppercase) + s.get(1..).unwrap_or("")
}

/// Returns the CamelCase name of wire names, split at '.', '_', '-', '['
/// and ']'.
pub fn class(wire: &[&str]) -> String {
    wire.iter()
        .flat_map(|w| w.split(['.', '_', '-', '[', ']']))
        .map(title)
        .collect()
}

/// Returns s as a Python string literal in double quotes.
pub fn quote(s: &str) -> String {
    let mut b = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' | '"' => b.extend(['\\', c]),
            '\n' => b += "\\n",
            '\t' => b += "\\t",
            '\0'..='\x1f' | '\x7f' => b += &format!("\\x{:02x}", c as u32),
            '\u{2028}' | '\u{2029}' | '\u{fffd}' => b += &format!("\\u{:04x}", c as u32),
            c => b.push(c),
        }
    }
    b + "\""
}

/// Returns the typing.Literal of values.
pub fn literal<S: AsRef<str>>(values: &[S]) -> String {
    format!(
        "Literal[{}]",
        values
            .iter()
            .map(|v| quote(v.as_ref()))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Returns text as a raw docstring at indent, ending in a newline.
pub fn doc(indent: &str, text: &str) -> String {
    let mut text = text.trim().replace("\"\"\"", "'''");
    if text.ends_with(['\\', '"']) {
        text.push(' ');
    }
    if !text.contains('\n') {
        return format!("{indent}r\"\"\"{text}\"\"\"\n");
    }
    let mut b = format!("{indent}r\"\"\"");
    for (i, line) in text.split('\n').enumerate() {
        let line = line.trim_end_matches([' ', '\t', '\r']);
        if i > 0 && !line.is_empty() {
            b += indent;
        }
        b += line;
        b.push('\n');
    }
    b + indent + "\"\"\"\n"
}

/// Returns items as the pieces of a Python tuple, to be joined with ", ".
pub fn tuple(items: &[String]) -> Vec<String> {
    match items {
        [] => vec!["()".to_string()],
        [one] => vec![format!("({one},)")],
        [first, middle @ .., last] => {
            let mut out = vec![format!("({first}")];
            out.extend_from_slice(middle);
            out.push(format!("{last})"));
            out
        }
    }
}

/// Returns head, the items joined with ", " and tail, broken between items
/// at width, with continuation lines under the first item.
pub fn wrap(width: usize, head: &str, items: &[String], tail: &str) -> String {
    let mut b = head.to_string();
    let mut col = head.len();
    for (i, item) in items.iter().enumerate() {
        let end = if i + 1 == items.len() { tail } else { "," };
        if i > 0 {
            if col + 1 + item.len() + end.len() > width {
                b += &format!("\n{}", " ".repeat(head.len()));
                col = head.len();
            } else {
                b.push(' ');
                col += 1;
            }
        }
        b += item;
        b += end;
        col += item.len() + end.len();
    }
    if items.is_empty() {
        b += tail;
    }
    b + "\n"
}
