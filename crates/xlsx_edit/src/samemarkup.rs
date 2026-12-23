use ooxml_xmlscan::Kind;

/// sameMarkup reports whether the XML fragments a and b read the same to
/// an XML processor: the same tokens in the same order, tags with the
/// same names and the same attributes in the same order with the same
/// decoded values, and character data that decodes the same (so &gt; and
/// >, or a CRLF and an LF, are the same; whitespace between tags is
/// > compared as text). Comments, CDATA sections, processing instructions
/// > and doctypes must match byte for byte. Text a fragment that does not
/// > lex is never the same as anything. A sheet whose plan moved content
/// > and moved it back reads the same as its input by this test, and gets
/// > the input's bytes back (rulings R2(b)). Cost: one pass over each,
/// > allocating only for a tag or a text whose bytes differ.
pub(crate) fn same_markup(a: &str, b: &str) -> bool {
    let (na, nb) = (a.len() as i64, b.len() as i64);
    let (mut i, mut j) = (0, 0);
    while i < na && j < nb {
        let (Ok(ta), Ok(tb)) = (ooxml_xmlscan::next(a, i), ooxml_xmlscan::next(b, j)) else {
            return false;
        };
        if !same_token(a, ta, b, tb) {
            return false;
        }
        (i, j) = (ta.end, tb.end);
    }
    i == na && j == nb
}

/// sameToken reports whether token ta of a and token tb of b read the
/// same (sameMarkup's rule for one token).
pub(crate) fn same_token(
    a: &str,
    ta: ooxml_xmlscan::Token,
    b: &str,
    tb: ooxml_xmlscan::Token,
) -> bool {
    if ta.kind != tb.kind {
        return false;
    }
    let (ra, rb) = (
        &a[ta.start as usize..ta.end as usize],
        &b[tb.start as usize..tb.end as usize],
    );
    if ra == rb {
        return true;
    }
    match ta.kind {
        Kind::Text => ooxml_xmlscan::decode_text(ra) == ooxml_xmlscan::decode_text(rb),
        Kind::EndTag => ta.name(a) == tb.name(b),
        Kind::StartTag | Kind::EmptyTag => ta.name(a) == tb.name(b) && same_attrs(a, ta, b, tb),
        _ => false,
    }
}

/// sameAttrs reports whether the tags ta of a and tb of b have the same
/// attributes in the same order with the same decoded values.
pub(crate) fn same_attrs(
    a: &str,
    ta: ooxml_xmlscan::Token,
    b: &str,
    tb: ooxml_xmlscan::Token,
) -> bool {
    let mut left = ooxml_xmlscan::attrs(a, ta);
    for y in ooxml_xmlscan::attrs(b, tb) {
        let same = left
            .next()
            .is_some_and(|x| x.name(a) == y.name(b) && x.value(a) == y.value(b));
        if !same {
            return false;
        }
    }
    left.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fragments that an XML processor reads the same are the same
    /// whatever their escaping, quoting or line ends; anything a reader
    /// can tell apart is not.
    #[test]
    fn same_markup_reads_the_same() {
        for (a, b, want) in [
            (
                r#"<c r="A1"><f>A1&gt;0</f></c>"#,
                r#"<c r="A1"><f>A1>0</f></c>"#,
                true,
            ),
            (
                "<c r=\"A1\"><f>\"a\r\nb\"</f></c>",
                "<c r=\"A1\"><f>\"a\nb\"</f></c>",
                true,
            ),
            (r#"<c r='A1' s="1"/>"#, r#"<c r="A1" s="1"/>"#, true),
            (r#"<c r="A1"  s="1"/>"#, r#"<c r="A1" s="1" />"#, true),
            (r#"<x a="&#65;"/>"#, r#"<x a="A"/>"#, true),
            ("", "", true),
            (
                r#"<c r="A1"><f>A1&gt;0</f></c>"#,
                r#"<c r="A1"><f>A1&lt;0</f></c>"#,
                false,
            ),
            (r#"<c r="A1"/>"#, r#"<c r="A2"/>"#, false),
            (r#"<c r="A1" s="1"/>"#, r#"<c s="1" r="A1"/>"#, false),
            (r#"<c r="A1" s="1"/>"#, r#"<c r="A1"/>"#, false),
            (r#"<c r="A1"/>"#, r#"<c r="A1"></c>"#, false),
            (r#"<x:c r="A1"/>"#, r#"<c r="A1"/>"#, false),
            (r#"<c r="A1"/>"#, r#"<c r="A1"/><c r="B1"/>"#, false),
            (r#"<c r="A1"/>"#, "", false),
            ("<!--a--><c/>", "<!-- a--><c/>", false),
            (r#"<c r="A1"#, r#"<c r="A1""#, false),
        ] {
            assert_eq!(same_markup(a, b), want, "{a} {b}");
            assert_eq!(same_markup(b, a), want, "{b} {a}");
        }
    }
}
