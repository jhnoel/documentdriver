use crate::*;
use gostd::strconv;

/// maxFixups bounds how often parseXML rewrites a well-formed construct
/// the tokenizer rejects (a character reference longer than it reads) and
/// parses again.
pub(crate) const MAX_FIXUPS: i64 = 64;

/// classify maps a tokenizer error to the error category reported for the
/// input: docxdriver's category where docxdriver was right (from quick-xml:
/// the leading clause of its message), a precise one where it accepted
/// what XML 1.0 forbids or named the fault wrongly. src is the text of the
/// failed parse. The category is the Err. When the input is in fact
/// well-formed (a character reference the tokenizer does not read), it
/// returns src with that construct rewritten, to be parsed again.
pub(crate) fn classify(src: &str, err: &gostd::Error) -> std::result::Result<String, String> {
    let Some((offset, msg)) =
        err.with_as(|se: &ooxml_tree::SyntaxError| (se.offset, se.msg.clone()))
    else {
        return Err(classify_namespace(src, err));
    };
    let b = src.as_bytes();
    let off = offset.clamp(0, b.len() as i64) as usize;
    // docxdriver stopped at a DTD before reaching anything after it.
    if src
        .find("<!DOCTYPE")
        .is_some_and(|i| i + "<!DOCTYPE".len() <= off)
    {
        return Err("contains a DTD".to_string());
    }
    let has = |prefixes: &[&str]| prefixes.iter().any(|p| msg.starts_with(p));
    let category = if has(&["XML declaration not at start"]) {
        // docxdriver's parser (quick-xml) accepted the constructs of the
        // first four cases, which XML 1.0 forbids; they are reported here
        // (docs/docx-integrity.md).
        "not well-formed: XML declaration not at the start"
    } else if has(&[
        "malformed XML declaration",
        "unsupported XML version",
        "unsupported encoding",
        "invalid standalone value",
        "unknown XML declaration attribute",
        "XML declaration without version",
    ]) {
        "not well-formed: malformed XML declaration"
    } else if has(&[
        "invalid processing instruction target",
        "processing instruction target",
    ]) {
        "not well-formed: invalid processing instruction target"
    } else if has(&["missing whitespace before attribute"]) {
        "not well-formed: missing white space between attributes"
    } else if has(&["< in value of attribute"]) {
        "not well-formed: < in an attribute value"
    } else if has(&["invalid or undefined reference"]) {
        return classify_ref(src, off);
    } else if has(&["CDATA section outside the document element"]) {
        "not well-formed: CDATA section outside the root element"
    } else if has(&["character data outside the document element"]) {
        "not well-formed: text outside the root element"
    } else if has(&["unterminated", "unsupported markup declaration"]) {
        "not well-formed: syntax error"
    } else if has(&[
        "\"--\" inside comment",
        "unexpected end tag",
        "end tag ",
        "expected > in end tag",
    ]) {
        "not well-formed: ill-formed document"
    } else if has(&["\"]]>\" in character data"]) {
        "not well-formed: ']]>' in text"
    } else if has(&["duplicate attribute"]) {
        // docxdriver reported this and the next as "position " (the clause
        // before the colon of quick-xml's "position N: ..." with the digits
        // removed).
        "not well-formed: duplicate attribute"
    } else if has(&["expected = after attribute", "expected quoted value"]) {
        "not well-formed: malformed attribute"
    } else if has(&["invalid name"]) {
        classify_name(b, off)
    } else if has(&["expected /> in"]) {
        "not well-formed: invalid element name"
    } else if has(&["element <"]) && msg.ends_with("not closed") {
        "not well-formed: unclosed element"
    } else if has(&["no document element"]) {
        "not well-formed: no root element"
    } else if has(&["more than one document element"]) {
        "not well-formed: more than one root element"
    } else if has(&["misplaced DOCTYPE"]) {
        "contains a DTD"
    } else if has(&["elements nested more than"]) {
        // docxdriver had no depth limit; the engine's tokenizer does.
        return Err(format!(
            "not well-formed: elements nested more than {} deep",
            ooxml_tree::MAX_DEPTH
        ));
    } else if has(&["invalid character or UTF-8 encoding"]) {
        "invalid UTF-8"
    } else {
        "not well-formed: syntax error"
    };
    Err(category.to_string())
}

/// classifyNamespace maps a namespace well-formedness error.
pub(crate) fn classify_namespace(src: &str, err: &gostd::Error) -> String {
    let msg = err.to_string();
    let undeclared = ooxml_tree::err_undeclared_prefix();
    if err.is(&undeclared) {
        let text = undeclared.to_string();
        let rest = msg.rfind(&text).map_or("", |i| &msg[i + text.len()..]);
        let p = gostd::strings::trim_space(rest);
        let p = strconv::unquote(p).unwrap_or_else(|_| p.to_string());
        return format!("undeclared namespace prefix {p}");
    }
    let category = if msg.contains("the xmlns prefix cannot be declared") {
        "reserved namespace prefix redeclared"
    } else if msg.contains("invalid binding of the xml namespace")
        || msg.contains("the xmlns namespace cannot be bound")
    {
        // Namespaces in XML forbids binding another prefix to the xml
        // namespace and any prefix to the xmlns namespace; docxdriver
        // allowed both.
        if binds_reserved(src) {
            "reserved namespace bound to a prefix"
        } else {
            "reserved namespace prefix redeclared"
        }
    } else if msg.contains("bound to empty namespace") {
        "namespace prefix bound to the empty name"
    } else if msg.contains("duplicate attribute") {
        "not well-formed: duplicate attribute"
    } else {
        "not well-formed: syntax error"
    };
    category.to_string()
}

/// classifyName maps an invalid element or attribute name at off.
pub(crate) fn classify_name(src: &[u8], off: usize) -> &'static str {
    let head = src.get(..off).unwrap_or(src);
    if head.ends_with(b"</") {
        "not well-formed: ill-formed document"
    } else if head.ends_with(b"<") {
        "not well-formed: invalid element name"
    } else {
        "not well-formed: invalid attribute name"
    }
}

/// isSpaceByte reports whether c is ASCII whitespace.
pub(crate) fn is_space_byte(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

/// classifyRef maps a reference the tokenizer rejected at off (src[off] is
/// '&'). A character reference docxdriver accepted is rewritten in decimal.
pub(crate) fn classify_ref(src: &str, off: usize) -> std::result::Result<String, String> {
    let b = src.as_bytes();
    let in_attr = b[..off.min(b.len())]
        .iter()
        .rev()
        .find(|&&c| c == b'>' || c == b'<')
        == Some(&b'<');
    let tail = src.get(off..).and_then(|t| t.get(1..)).unwrap_or("");
    let body = tail
        .find([';', '<'])
        .filter(|&i| tail.as_bytes()[i] == b';')
        .map(|i| &tail[..i]);
    let Some(body) = body else {
        return Err(if in_attr {
            "not well-formed: invalid reference in attribute value".to_string()
        } else {
            "not well-formed: ill-formed document".to_string()
        });
    };
    if let Some(r) = char_ref(body) {
        if !ooxml_xmlscan::is_xml_char(r) {
            return Err(char_not_allowed(r));
        }
        let canon = format!("#{}", r as u32);
        if canon == body {
            return Err("not well-formed: syntax error".to_string()); // cannot happen: the tokenizer reads this form
        }
        return Ok([&src[..off + 1], &canon, &tail[body.len()..]].concat());
    }
    Err(if in_attr {
        "not well-formed: invalid reference in attribute value".to_string()
    } else if body.starts_with('#') {
        "not well-formed: invalid character reference".to_string()
    } else {
        "not well-formed: undefined entity".to_string()
    })
}

/// bindsReserved reports whether a declaration in src binds a prefix other
/// than xml to the xml namespace, or any prefix to the xmlns namespace.
pub(crate) fn binds_reserved(src: &str) -> bool {
    [(XML_NS, "xml"), (XMLNS_NS, "")]
        .iter()
        .any(|(uri, allowed)| {
            ['"', '\''].iter().any(|q| {
                let quoted = format!("{q}{uri}{q}");
                src.match_indices(&quoted)
                    .any(|(i, _)| declared_prefix(&src[..i]).is_some_and(|p| p != *allowed))
            })
        })
}

/// declaredPrefix returns the prefix of the namespace declaration whose
/// value starts right after head (head ends in xmlns:p= and white space).
pub(crate) fn declared_prefix(head: &str) -> Option<&str> {
    let space = [' ', '\t', '\r', '\n'];
    let h = head
        .trim_end_matches(space)
        .strip_suffix('=')?
        .trim_end_matches(space);
    let name = &h[h.rfind(space).map_or(0, |i| i + 1)..];
    name.strip_prefix("xmlns:")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fault is a tokenizer error at offset with message msg.
    fn fault(offset: i64, msg: &str) -> gostd::Error {
        gostd::Error::of(ooxml_tree::SyntaxError {
            offset,
            line: 1,
            msg: msg.to_string(),
        })
    }

    #[test]
    fn categories() {
        for (src, off, msg, want) in [
            (
                "<a></1>",
                5,
                "invalid name",
                "not well-formed: ill-formed document",
            ),
            (
                "<1/>",
                1,
                "invalid name",
                "not well-formed: invalid element name",
            ),
            (
                "<a 1=''/>",
                3,
                "invalid name",
                "not well-formed: invalid attribute name",
            ),
            (
                "<a",
                9,
                "unterminated start tag",
                "not well-formed: syntax error",
            ),
            (
                "<a>",
                3,
                "element <a> not closed",
                "not well-formed: unclosed element",
            ),
            (
                "<!DOCTYPE a><a",
                14,
                "unterminated start tag",
                "contains a DTD",
            ),
            (
                "<a>&nbsp;</a>",
                3,
                "invalid or undefined reference",
                "not well-formed: undefined entity",
            ),
            (
                "<a>&#x;</a>",
                3,
                "invalid or undefined reference",
                "not well-formed: invalid character reference",
            ),
            (
                "<a>&#1;</a>",
                3,
                "invalid or undefined reference",
                "character U+0001 is not allowed in XML",
            ),
            (
                "<a>&b</a>",
                3,
                "invalid or undefined reference",
                "not well-formed: ill-formed document",
            ),
            (
                "<a b='&c;'/>",
                6,
                "invalid or undefined reference",
                "not well-formed: invalid reference in attribute value",
            ),
        ] {
            assert_eq!(
                classify(src, &fault(off, msg)),
                Err(want.to_string()),
                "{src}"
            );
        }
        assert_eq!(
            classify(
                "<a>&#x0041;é</a>",
                &fault(3, "invalid or undefined reference")
            ),
            Ok("<a>&#65;é</a>".to_string())
        );
    }

    #[test]
    fn reserved_bindings() {
        assert!(binds_reserved(
            "<a xmlns:p = 'http://www.w3.org/XML/1998/namespace'/>"
        ));
        assert!(!binds_reserved(
            "<a xmlns:xml='http://www.w3.org/XML/1998/namespace'/>"
        ));
        assert!(!binds_reserved("<a b='http://www.w3.org/2000/xmlns/'/>"));
        assert!(binds_reserved(
            "<a xmlns:q=\"http://www.w3.org/2000/xmlns/\"/>"
        ));
        let undeclared = gostd::errors::wrapping(
            "undeclared namespace prefix \"p\"",
            vec![ooxml_tree::err_undeclared_prefix()],
        );
        assert_eq!(
            classify_namespace("<p:a/>", &undeclared),
            "undeclared namespace prefix p"
        );
    }
}
