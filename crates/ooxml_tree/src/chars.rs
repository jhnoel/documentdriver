use ooxml_xmlscan::is_xml_char;

/// refAt parses the reference starting at b[0] == '&'. It returns its length
/// including the ';', and None if it is not
/// a predefined entity or a legal character reference. checkRefs uses it to
/// validate references in text and attribute values: xmlscan's decoders keep
/// a malformed reference as written and cannot validate one, so this stays
/// with the tokenizer (it decodes nothing callers read).
pub(crate) fn ref_at(b: &str) -> Option<usize> {
    let end = b.bytes().take(64).skip(1).position(|c| c == b';')? + 1;
    let body = &b[1..end];
    if matches!(body, "amp" | "lt" | "gt" | "quot" | "apos") {
        return Some(end + 1);
    }
    let num = body.strip_prefix('#')?;
    let v = match num.strip_prefix('x') {
        Some(hex) if all_hex(hex) => u32::from_str_radix(hex, 16),
        None if all_digits(num) => num.parse(),
        _ => return None,
    };
    let c = char::from_u32(v.ok()?)?;
    is_xml_char(c).then_some(end + 1)
}

/// allHex reports whether every byte of s is a hexadecimal digit.
pub(crate) fn all_hex(s: &str) -> bool {
    s.bytes().all(|c| c.is_ascii_hexdigit())
}

/// allDigits reports whether every byte of s is a decimal digit.
pub(crate) fn all_digits(s: &str) -> bool {
    s.bytes().all(|c| c.is_ascii_digit())
}

/// EscapeText escapes s for use as character data.
pub fn escape_text(s: &str) -> Vec<u8> {
    ooxml_xmlscan::escape_text(s).into_owned().into_bytes()
}
