/// IsSpace reports whether c is XML whitespace (the S production: space,
/// tab, line feed, carriage return).
pub fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

/// IsNameStart reports whether r may start an XML Name (NameStartChar,
/// XML 1.0 fifth edition).
pub fn is_name_start(r: char) -> bool {
    matches!(r,
        ':' | '_' | 'A'..='Z' | 'a'..='z'
        | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}' | '\u{370}'..='\u{37D}'
        | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}' | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}'
        | '\u{3001}'..='\u{D7FF}' | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

/// IsNameChar reports whether r may continue an XML Name (NameChar).
pub fn is_name_char(r: char) -> bool {
    is_name_start(r)
        || matches!(r, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

/// IsXMLChar reports whether r is a legal XML 1.0 character (the Char
/// production). It is the one definition of the class: InvalidCharAt
/// and every format's check of text it stores or shows call it.
pub fn is_xml_char(r: char) -> bool {
    matches!(r, '\t' | '\n' | '\r' | ' '..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')
}

/// ValidChars reports whether s is valid UTF-8 made only of characters
/// XML 1.0 allows (tab, line feed, carriage return and the ranges from
/// U+0020; no other control characters, surrogates, U+FFFE or U+FFFF).
pub fn valid_chars(s: &str) -> bool {
    invalid_char_at(s) < 0
}

/// InvalidCharAt returns the byte offset of the first character of s
/// that XML 1.0 cannot hold (a control character other than tab, line
/// feed and carriage return, a surrogate, U+FFFE, U+FFFF, or a byte that
/// is not valid UTF-8), or -1 when every character can be stored. The
/// class is IsXMLChar's; the tokenizer runs it over every byte of every
/// part, so ASCII from U+0020 is passed without a call.
pub fn invalid_char_at(s: &str) -> i64 {
    // In valid UTF-8 the only characters past U+0020 that XML refuses are
    // U+FFFE and U+FFFF: EF BF BE and EF BF BF.
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if let Some(block) = b[i..].first_chunk::<16>()
            && !block
                .iter()
                .fold(false, |a, &c| a | (c < 0x20) | (c == 0xEF))
        {
            i += 16;
            continue;
        }
        // A block that may hold one, or the last bytes.
        let end = b.len().min(i + 16);
        while i < end {
            let c = b[i];
            if c < 0x20 && !is_space(c) || c == 0xEF && b[i + 1] == 0xBF && b[i + 2] >= 0xBE {
                return i as i64;
            }
            i += 1;
        }
    }
    -1
}

/// ValidName reports whether s is an XML Name.
pub fn valid_name(s: &str) -> bool {
    let mut r = s.chars();
    r.next().is_some_and(is_name_start) && r.all(is_name_char)
}

/// ValidQName reports whether s is a qualified name (Namespaces in XML):
/// a Name with at most one colon, at neither end.
pub fn valid_q_name(s: &str) -> bool {
    if !valid_name(s) {
        return false;
    }
    match s.split_once(':') {
        Some((prefix, local)) => !prefix.is_empty() && !local.is_empty() && !local.contains(':'),
        None => true,
    }
}

/// Is invalid_char_at for bytes that may not be UTF-8: a byte that is not
/// part of a valid encoding is a character XML cannot hold.
pub fn invalid_char_at_bytes(b: &[u8]) -> i64 {
    let (s, bad) = match std::str::from_utf8(b) {
        Ok(s) => (s, -1),
        Err(e) => {
            let n = e.valid_up_to();
            (std::str::from_utf8(&b[..n]).unwrap_or(""), n as i64)
        }
    };
    match invalid_char_at(s) {
        -1 => bad,
        i => i,
    }
}
