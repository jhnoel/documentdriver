use gostd::unicode::utf16;
use ooxml_xmlscan::is_xml_char;
use std::borrow::Cow;

/// UnescapeX decodes the _xHHHH_ escapes SpreadsheetML strings use for
/// characters XML cannot carry (ECMA-376 Part 1 §22.9.2.19, ST_Xstring):
/// "_x" and exactly four hex digits (either case) and "_" stand for that
/// UTF-16 code unit. A literal "_x0041_" is stored as "_x005F_x0041_": the
/// first escape decodes to "_" and decoding resumes after it, so the rest
/// stays literal. A high surrogate followed by an escaped low surrogate
/// is one rune; an unpaired surrogate is U+FFFD. Anything that is not a
/// complete escape is kept as it is. UnescapeX returns s itself when it
/// holds no "_x", so the common case costs no allocation.
///
/// It applies to shared strings, inline strings and t="str" values; never
/// to formulas, which do not use the escape.
pub fn unescape_x(s: &str) -> Cow<'_, str> {
    let Some(mut i) = s.find("_x") else {
        return Cow::Borrowed(s);
    };
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut copied = 0;
    while i < b.len() {
        let Some(u) = escape_at(b, i) else {
            i += 1;
            continue;
        };
        out.push_str(&s[copied..i]);
        i += 7;
        // An unpaired surrogate is no character.
        let mut r = char::from_u32(u as u32).unwrap_or(char::REPLACEMENT_CHARACTER);
        if (0xD800..0xDC00).contains(&u)
            && let Some(lo) = escape_at(b, i).filter(|lo| (0xDC00..=0xDFFF).contains(lo))
        {
            r = utf16::decode_rune(u as u32, lo as u32);
            i += 7;
        }
        out.push(r);
        copied = i;
    }
    out.push_str(&s[copied..]);
    Cow::Owned(out)
}

/// escapeAt reads an _xHHHH_ escape at s[i:].
pub(crate) fn escape_at(s: &[u8], i: usize) -> Option<u16> {
    let e = s.get(i..)?.first_chunk::<7>()?;
    if e[0] != b'_' || e[1] != b'x' || e[6] != b'_' {
        return None;
    }
    e[2..6].iter().try_fold(0u16, |u, &c| {
        Some(u << 4 | (c as char).to_digit(16)? as u16)
    })
}

/// EscapeX encodes s for a SpreadsheetML string before XML escaping: a
/// control character other than tab and line feed, U+FFFE and U+FFFF
/// become _xHHHH_ (upper-case hex), and the "_" of anything that would
/// read as an escape becomes "_x005F_", so UnescapeX(EscapeX(s)) == s.
/// That includes "_xHHHH" followed by a character EscapeX itself escapes,
/// whose escape would supply the closing "_" (edit's escapeCellText missed
/// it: "_x0000\x01" came back as "\x00x0001_"). Bytes that are not UTF-8
/// are kept as they are. It allocates the result once.
pub fn escape_x(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut copied = 0;
    for (i, r) in s.char_indices() {
        if r == '_'
            && i + 7 <= b.len()
            && b[i + 1] == b'x'
            && is_hex4(&b[i + 2..i + 6])
            && s[i + 6..]
                .chars()
                .next()
                .is_some_and(|next| next == '_' || needs_x(next))
        {
            out.push_str(&s[copied..i]);
            out.push_str("_x005F_");
            copied = i + 1;
            continue;
        }
        if needs_x(r) {
            out.push_str(&s[copied..i]);
            out.push_str(&format!("_x{:04X}_", r as u32 & 0xFFFF));
            copied = i + r.len_utf8();
        }
    }
    out.push_str(&s[copied..]);
    out
}

/// needsX reports whether EscapeX writes r as _xHHHH_: a character XML
/// cannot hold (xmlscan.IsXMLChar), and carriage return, which Excel
/// escapes too. A byte that is not UTF-8 decodes as U+FFFD and is kept.
pub(crate) fn needs_x(r: char) -> bool {
    r == '\r' || !is_xml_char(r)
}

/// isHex4 reports whether every byte of s, the digits of an _xHHHH_ escape,
/// is an ASCII hexadecimal digit (the caller passes exactly four).
pub(crate) fn is_hex4(s: &[u8]) -> bool {
    s.iter().all(u8::is_ascii_hexdigit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape() {
        for (s, want) in [
            ("plain", "plain"),
            ("_x000D_", "\r"),
            ("a_x0009_b", "a\tb"),
            ("_x005F_x0041_", "_x0041_"),
            ("_x005f_", "_"),
            ("_x00e9_", "é"),
            ("_xD83D__xDE00_", "\u{1F600}"),
            ("_xD83D_", "\u{FFFD}"),
            ("_xDE00_x", "\u{FFFD}x"),
            ("_x12_", "_x12_"),
            ("_xGGGG_", "_xGGGG_"),
            ("__x0041_", "_A"),
            ("_x0041", "_x0041"),
            ("x_x0041__x0042_y_x0043", "xABy_x0043"),
            ("_xé41_é_x0041_é", "_xé41_éAé"),
            ("_xD83D__x0041_", "\u{FFFD}A"),
        ] {
            assert_eq!(unescape_x(s), want, "unescape_x({s:?})");
        }
    }

    #[test]
    fn escape() {
        for (s, want) in [
            ("plain", "plain"),
            ("a\tb\nc", "a\tb\nc"),
            ("\r", "_x000D_"),
            ("\x01", "_x0001_"),
            ("\u{FFFE}", "_xFFFE_"),
            ("_x0041_", "_x005F_x0041_"),
            ("_x00G1_", "_x00G1_"),
            ("_x41_", "_x41_"),
        ] {
            assert_eq!(escape_x(s), want, "escape_x({s:?})");
        }
    }

    /// unescape_x undoes escape_x for any string.
    #[test]
    fn round_trip() {
        for s in [
            "",
            "_x0041_",
            "\r\n",
            "\0",
            "_x005F_",
            "\u{FFFF}",
            "_x",
            "_x0000\x01",
            "_x0041é",
            "é_xD83D__xDE00_",
            "__x005F__",
        ] {
            assert_eq!(unescape_x(&escape_x(s)), s);
        }
    }

    /// escape_x writes as _xHHHH_ exactly the characters XML cannot store,
    /// and carriage return, as Excel does.
    #[test]
    fn xml_char_rows() {
        let mut rows: Vec<(char, bool)> = ('\0'..' ')
            .map(|r| (r, matches!(r, '\t' | '\n' | '\r')))
            .collect();
        rows.extend([('\u{FFFE}', false), ('\u{FFFF}', false)]);
        rows.extend(
            [
                ' ',
                '\x7F',
                '\u{85}',
                '\u{D7FF}',
                '\u{E000}',
                '\u{FFFD}',
                '\u{10000}',
                '\u{1F600}',
                '\u{10FFFF}',
            ]
            .map(|r| (r, true)),
        );
        for (r, ok) in rows {
            let s = format!("a{r}b");
            assert_eq!(escape_x(&s) != s, !ok || r == '\r', "escape_x({r:?})");
        }
    }
}
