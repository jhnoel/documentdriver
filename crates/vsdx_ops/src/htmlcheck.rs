use crate::*;
use std::rc::Rc;

/// CheckHTML checks every html field of p (text.set's html, and
/// object.add's when it is set) against the vsdx text grammar, with no
/// document open: it is the plan's document-independent html pass, so a
/// plan whose html is bad is refused before the drawing is read. It
/// returns every fault, in op order, each an invalid_operation at
/// ops[n].html with the element or attribute at fault on the path:
/// ops[n].html<a> for an element, ops[n].html@bogus for an attribute,
/// ops[n].html@style with the CSS property in the message for a style
/// property, and ops[n].html@data-color for a data-color. It returns
/// none when every html field is in the grammar. Chunk CC5.
pub fn check_html(p: Option<&Plan>) -> cli::Errors {
    let Some(p) = p else {
        return cli::Errors::default();
    };
    let fault = |(i, s): (usize, &Rc<dyn Spec>)| {
        let (msg, field) = html_fault(html_of(&**s)?)?;
        Some(cli::Error::new(
            cli::CODE_INVALID_OPERATION,
            &cli::join(&cli::index("ops", i as i64), &field),
            msg,
        ))
    };
    p.ops.iter().enumerate().filter_map(fault).collect()
}

/// htmlOf returns the html field of s and whether s carries one:
/// text.set's html (required) and object.add's html when set.
pub(crate) fn html_of(s: &dyn Spec) -> Option<&str> {
    if let Some(v) = spec_as::<TextSetSpec>(s) {
        return Some(&v.html);
    }
    spec_as::<ObjectAddSpec>(s)?.html.as_deref()
}

/// htmlFault checks html against the vsdx text grammar and reports the
/// first fault: its message (text.ParseHTML's error without the "text: "
/// prefix) and its path field, "html" with the element or attribute at
/// fault after it, or false when html is in the grammar.
pub(crate) fn html_fault(html: &str) -> Option<(String, String)> {
    let err = vsdx_text::parse_html(html).err()?.to_string();
    let msg = err.strip_prefix("text: ").unwrap_or(&err);
    Some((msg.to_string(), format!("html{}", html_field_of(msg))))
}

/// htmlFieldOf returns the path suffix naming what a grammar error is
/// about, from its message: "<a>" for an element, "@bogus" for an
/// attribute, "@data-color" for a data attribute the grammar reads by
/// name (a data-color, data-ref, data-kind, data-char), and "@style"
/// for a CSS style property, whose name stays in the message. Anything
/// else has no suffix: bare "html".
pub(crate) fn html_field_of(msg: &str) -> String {
    if let Some(name) = names_after(msg, "attribute ").find(|n| starts_lower(n)) {
        return format!("@{name}");
    }
    let closed = |n: &&str| {
        starts_lower(n)
            && msg
                .as_bytes()
                .get(n.as_ptr() as usize - msg.as_ptr() as usize + n.len())
                == Some(&b'>')
    };
    if let Some(name) = names_after(msg, "element <").find(closed) {
        return format!("<{name}>");
    }
    if let Some(name) = names_after(msg, "data-").find(|n| !n.is_empty()) {
        return format!("@data-{name}");
    }
    if msg.contains("style property") || msg.contains(" style: ") || has_css_property_lead(msg) {
        return "@style".to_string();
    }
    String::new()
}

/// hasCSSPropertyLead reports whether msg opens with a CSS property the
/// grammar reads, as a style value error words it ("color:red: ...",
/// "font-weight:normal inside <b>").
pub(crate) fn has_css_property_lead(msg: &str) -> bool {
    CSS_PROPERTY_LEADS.iter().any(|prop| {
        msg.strip_prefix(prop)
            .is_some_and(|rest| rest.starts_with([':', ' ']))
    })
}

/// cssPropertyLeads are the CSS properties of the text grammar, as the
/// style value errors name them.
pub(crate) static CSS_PROPERTY_LEADS: &[&str] = &[
    "color",
    "font-size",
    "font-weight",
    "font-style",
    "font-family",
    "text-decoration",
    "text-align",
    "line-height",
    "margin-top",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "text-indent",
];

/// The names ([a-z0-9-]*, as long as they go) that follow each lead in
/// msg, in order: what a grammar error is about, as internal/vsdx/text
/// words it.
fn names_after<'a>(msg: &'a str, lead: &'a str) -> impl Iterator<Item = &'a str> {
    msg.match_indices(lead).map(move |(i, _)| {
        let rest = &msg[i + lead.len()..];
        let n = rest
            .bytes()
            .take_while(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'-'))
            .count();
        &rest[..n]
    })
}

/// Reports whether name starts with a letter of a to z.
fn starts_lower(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a grammar error is about, from its message.
    #[test]
    fn html_fields() {
        for (msg, want) in [
            ("element <a> is not in the grammar", "<a>"),
            ("element <A>, element <b>", "<b>"),
            ("attribute bogus on <p>", "@bogus"),
            ("attribute \"x\": attribute y1-z", "@y1-z"),
            ("data-color #00FF00 differs", "@data-color"),
            ("color:red: want #RRGGBB", "@style"),
            ("font-weight:normal inside <b>", "@style"),
            ("colorful", ""),
            ("style property letter-spacing", "@style"),
        ] {
            assert_eq!(html_field_of(msg), want, "{msg}");
        }
    }
}
