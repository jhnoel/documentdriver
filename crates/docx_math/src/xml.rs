use gostd::unicode;
use ooxml_tree::{Kind, Node};
use std::borrow::Cow;

// The helpers below match elements and attributes by local name, as Word
// and docxdriver read OMML; namespaces are checked where they matter.

/// OMMLNS is the Office Math namespace bound to the m: prefix.
pub const OMMLNS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// wordNS is the WordprocessingML namespace.
pub(crate) const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// localName returns the part of a qualified name after its last colon.
pub(crate) fn local_name(qname: &str) -> &str {
    qname.rsplit_once(':').map_or(qname, |(_, local)| local)
}

/// isElem reports whether n is an element with local name local, in any
/// namespace (DocxXml::is_local).
pub(crate) fn is_elem(n: Node, local: &str) -> bool {
    n.kind() == Kind::ElementNode && local_name(n.name()) == local
}

/// elemName returns an element's local name, or "" for other nodes.
pub(crate) fn elem_name(n: Node) -> &'static str {
    if n.kind() != Kind::ElementNode {
        return "";
    }
    local_name(n.name())
}

/// childElem returns the first child of n (which may be absent) with local
/// name local (DocxXml::child_local).
pub(crate) fn child_elem(n: Option<Node>, local: &str) -> Option<Node> {
    n?.children_seq().find(|c| is_elem(*c, local))
}

/// attr returns the value of the first attribute of n whose local name is
/// local, namespace declarations included (DocxXml::attr).
pub(crate) fn attr(n: Option<Node>, local: &str) -> Option<Cow<'static, str>> {
    let n = n.filter(|n| n.kind() == Kind::ElementNode)?;
    n.attrs_seq()
        .find(|(name, _)| local_name(name) == local)
        .map(|(_, value)| value)
}

/// textContent concatenates the decoded text and CDATA of n and its
/// descendants, like the DOM textContent. It stops below depth levels.
pub(crate) fn text_content(n: Node) -> String {
    let mut b = String::new();
    append_text(&mut b, n, 0);
    b
}

/// appendText appends the decoded text and CDATA descendants of n to b, bounded by depth.
pub(crate) fn append_text(b: &mut String, n: Node, depth: i64) {
    match n.kind() {
        Kind::TextNode => decode_text(b, n.raw_string()),
        Kind::CDataNode => {
            let r = n.raw_string();
            normalize_line_ends(
                b,
                r.get("<![CDATA[".len()..r.len().saturating_sub("]]>".len()))
                    .unwrap_or(""),
            );
        }
        Kind::ElementNode | Kind::DocumentNode => {
            if depth > ooxml_tree::MAX_DEPTH {
                return;
            }
            for c in n.children_seq() {
                append_text(b, c, depth + 1);
            }
        }
        _ => {}
    }
}

/// decodeText writes character data as written in a parsed part, decoded:
/// the predefined entities and character references are expanded and line
/// ends normalised. The tokenizer has checked every reference.
pub(crate) fn decode_text(b: &mut String, raw: &str) {
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        normalize_line_ends(b, &rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else {
            b.push_str(rest);
            return;
        };
        b.push_str(&reference(&rest[1..end]));
        rest = &rest[end + 1..];
    }
    normalize_line_ends(b, rest);
}

/// normalizeLineEnds writes raw with CRLF and lone CR as LF, as docxdriver
/// does to every part before parsing it.
pub(crate) fn normalize_line_ends(b: &mut String, raw: &str) {
    let mut rest = raw;
    while let Some(i) = rest.find('\r') {
        b.push_str(&rest[..i]);
        b.push('\n');
        rest = &rest[i + 1..];
        rest = rest.strip_prefix('\n').unwrap_or(rest);
    }
    b.push_str(rest);
}

/// reference expands the body of an entity or character reference.
pub(crate) fn reference(name: &str) -> String {
    match name {
        "lt" => return "<".into(),
        "gt" => return ">".into(),
        "amp" => return "&".into(),
        "quot" => return "\"".into(),
        "apos" => return "'".into(),
        _ => {}
    }
    if let Some(num) = name.strip_prefix('#') {
        let (num, base) = num.strip_prefix('x').map_or((num, 10), |hex| (hex, 16));
        if let Ok(v) = gostd::strconv::parse_int(num, base, 32)
            && (0..=char::MAX as i64).contains(&v)
        {
            // A surrogate becomes U+FFFD.
            return char::from_u32(v as u32)
                .unwrap_or(char::REPLACEMENT_CHARACTER)
                .to_string();
        }
    }
    format!("&{name};")
}

/// escapeText escapes character data as docxdriver's html::escape_text does.
pub(crate) fn escape_text(s: &str) -> String {
    let mut b = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => b.push_str("&amp;"),
            '<' => b.push_str("&lt;"),
            '>' => b.push_str("&gt;"),
            _ => b.push(c),
        }
    }
    b
}

/// escapeAttr also escapes the double quote (html::escape_attr and
/// mathml_omml::escape_xml).
pub(crate) fn escape_attr(s: &str) -> String {
    escape_text(s).replace('"', "&quot;")
}

/// isAlphabetic is the Alphabetic property, as Go's Unicode tables have it.
pub(crate) fn is_alphabetic(r: char) -> bool {
    unicode::is_letter(r)
        || unicode::is(unicode::NL, r)
        || unicode::is(unicode::OTHER_ALPHABETIC, r)
}

/// onOff reads an ST_OnOff property element (ECMA-376 Part 1, 22.9.2):
/// absent is off, present without a value is on, "true", "on" and "1" are
/// on and anything else is off.
pub(crate) fn on_off(el: Option<Node>) -> bool {
    el.is_some() && attr(el, "val").is_none_or(|v| matches!(&*v, "true" | "on" | "1"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decoded character data: references, line ends, a surrogate and an unknown entity.
    #[test]
    fn decode() {
        for (raw, want) in [
            ("a&lt;&#x41;&#66;\r\nb\rc", "a<AB\nb\nc"),
            ("&#13;\n", "\r\n"),
            ("\r&#10;", "\n\n"),
            ("&#xD800;&foo;&#x110000;", "\u{fffd}&foo;&#x110000;"),
            ("é&amp", "é&amp"),
        ] {
            let mut b = String::new();
            decode_text(&mut b, raw);
            assert_eq!(b, want, "{raw:?}");
        }
    }
}
