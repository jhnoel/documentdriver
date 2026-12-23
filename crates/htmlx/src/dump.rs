use crate::*;

/// Dump renders a tree as an indented outline (elements, attributes and
/// quoted text), the form the docx golden files record.
pub fn dump(n: &Node) -> String {
    let mut b = String::new();
    walk(&mut b, n, 0);
    b
}

/// Appends the outline of the children of `n`, `d` levels deep, to `b`.
/// The recursion is as deep as the tree: at most `MAX_DEPTH`.
fn walk(b: &mut String, n: &Node, d: usize) {
    let indent = "  ".repeat(d);
    for c in &n.kids {
        b.push_str(&indent);
        if c.tag.is_empty() {
            quote(b, &c.text);
            b.push('\n');
            continue;
        }
        b.push('<');
        b.push_str(&c.tag);
        b.push_str(">\n");
        for a in &c.attrs {
            b.push_str(&indent);
            b.push_str("  ");
            b.push_str(&a.name);
            b.push('=');
            quote(b, &a.value);
            b.push('\n');
        }
        walk(b, c, d + 1);
    }
}

/// Appends `s` in double quotes, escaping only backslash, quote and
/// newline, so dumps compare across implementations.
fn quote(b: &mut String, s: &str) {
    b.push('"');
    for c in s.chars() {
        match c {
            '\\' => b.push_str("\\\\"),
            '"' => b.push_str("\\\""),
            '\n' => b.push_str("\\n"),
            _ => b.push(c),
        }
    }
    b.push('"');
}
