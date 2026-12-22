use ooxml_xmlscan as xmlscan;

/// threshold_text returns the val attribute of t, a start tag of xml, when
/// t is a cfvo (a threshold of a colour scale, data bar or icon set) whose
/// val can hold a formula: any type but min and max, and a val with more
/// than the characters of a plain number.
pub(crate) fn threshold_text(xml: &str, t: xmlscan::Token) -> Option<xmlscan::Attr> {
    if t.local(xml) != "cfvo"
        || xmlscan::find_attr(xml, t, "type")
            .is_some_and(|a| matches!(&*a.value(xml), "min" | "max"))
    {
        return None;
    }
    xmlscan::find_attr(xml, t, "val")
        .filter(|a| a.value(xml).contains(|c| !"0123456789.,+-% ".contains(c)))
}

/// escape_formula returns text escaped to replace the formula text that
/// formula_texts gave at xml[start:]: as element text after a tag, comment
/// or CDATA section and in place of a CDATA section, else as the value of
/// the attribute whose quote is before it.
pub fn escape_formula(xml: &str, start: i64, text: &str) -> String {
    let (xml, start) = (xml.as_bytes(), start as usize);
    let before = xml[start - 1];
    if before != b'>' && xml[start] != b'<' {
        return xmlscan::escape_attr(text, before).into_owned();
    }
    xmlscan::escape_text(text).into_owned()
}
