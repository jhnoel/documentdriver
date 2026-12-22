/// CanonicalizeNoteInner returns the canonical body of a footnote or endnote:
/// "" when blank, the bare text of a single plain one-line paragraph, and
/// otherwise the block markup with paragraph id/ord attributes removed.
pub fn canonicalize_note_inner(rendered: &str) -> String {
    let trimmed = gostd::strings::trim_space(rendered);
    if trimmed.is_empty() {
        return String::new();
    }
    let stripped = strip_para_address_attrs(trimmed);
    if let Some(inner) = stripped
        .strip_prefix("<p>")
        .and_then(|rest| rest.strip_suffix("</p>"))
        && !inner.contains('<')
        && !stripped.contains('\n')
    {
        return inner.to_string();
    }
    stripped
}

/// StripParaAddressAttrs removes ` id="…"` and ` ord="…"` from every
/// paragraph (p, h1..h6) opening tag in markup, keeping everything else.
pub fn strip_para_address_attrs(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut rest = markup;
    // Every cut is at an ASCII byte or just after one, a boundary.
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..=lt]);
        let after = &rest[lt + 1..];
        let name_end = after
            .bytes()
            .position(|c| !c.is_ascii_alphanumeric())
            .unwrap_or(after.len());
        let is_para = match after.as_bytes()[..name_end] {
            [b'p'] => true,
            [b'h', level] => (b'1'..=b'6').contains(&level),
            _ => false,
        };
        rest = after;
        if is_para && after.as_bytes().get(name_end) == Some(&b' ') {
            let tag_end = after.find('>').map_or(after.len(), |k| k + 1);
            out.push_str(&strip_one_attr(
                &strip_one_attr(&after[..tag_end], "id"),
                "ord",
            ));
            rest = &after[tag_end..];
        }
    }
    out.push_str(rest);
    out
}

/// stripOneAttr removes attribute attr occurrences from tag markup.
pub(crate) fn strip_one_attr(tag: &str, attr: &str) -> String {
    let needle = format!(" {attr}=\"");
    let mut out = String::with_capacity(tag.len());
    let mut rest = tag;
    while let Some(pos) = rest.find(&needle) {
        let Some((_, after)) = rest[pos + needle.len()..].split_once('"') else {
            break;
        };
        out.push_str(&rest[..pos]);
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_inner() {
        for (input, want) in [
            (" \n", ""),
            ("<p id=\"0A\" ord=\"2\">a &amp; b</p>", "a &amp; b"),
            ("<p id=\"0A\"><b>a</b></p>", "<p><b>a</b></p>"),
            ("<h2 ord=\"1\" class=\"x\">é</h2>", "<h2 class=\"x\">é</h2>"),
            ("<pre id=\"1\">", "<pre id=\"1\">"),
            ("<p id=\"open", "<p id=\"open"),
            ("a<é", "a<é"),
        ] {
            assert_eq!(canonicalize_note_inner(input), want, "{input}");
        }
    }
}
