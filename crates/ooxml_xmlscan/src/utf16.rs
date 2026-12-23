use crate::*;
use std::borrow::Cow;

/// IsUTF16 reports whether src starts with a UTF-16 byte order mark, little
/// or big endian. XML asks for one on every UTF-16 entity, so nothing else
/// is taken for UTF-16.
pub fn is_utf16(src: &[u8]) -> bool {
    matches!(src, [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..])
}

/// utf16Runes returns the characters of src after its UTF-16 byte order
/// mark, an error for a surrogate without its pair; None when src does not
/// have the mark or a whole number of units.
fn utf16_runes(
    src: &[u8],
) -> Option<impl Iterator<Item = Result<char, std::char::DecodeUtf16Error>>> {
    let unit: fn([u8; 2]) -> u16 = match src {
        [0xFF, 0xFE, ..] => u16::from_le_bytes,
        [0xFE, 0xFF, ..] => u16::from_be_bytes,
        _ => return None,
    };
    let units = src[2..].chunks_exact(2);
    units
        .remainder()
        .is_empty()
        .then(|| char::decode_utf16(units.map(move |c| unit([c[0], c[1]]))))
}

/// UTF16Size returns the length of DecodeUTF16's text, without decoding:
/// what a limit on the text is checked against. It is at most one and a
/// half times the length of src.
pub fn utf16_size(src: &[u8]) -> Option<usize> {
    utf16_runes(src)?.try_fold(0, |n, c| Some(n + c.ok()?.len_utf8()))
}

/// DecodeUTF16 returns src, which starts with a UTF-16 byte order mark, as
/// UTF-8 without the mark, and None when src is not well-formed UTF-16. An
/// XML declaration keeps the encoding it names (DeclareUTF8).
pub fn decode_utf16(src: &[u8]) -> Option<String> {
    let mut text = String::with_capacity(utf16_size(src)?);
    text.extend(utf16_runes(src)?.flatten());
    Some(text)
}

/// DeclareUTF8 returns src with the encoding its XML declaration names, if
/// it has one that names any, replaced by UTF-8: the text of a part that was
/// decoded from UTF-16 is read, and written, as UTF-8. Text that needs no
/// change is returned as it is.
pub fn declare_utf8(src: &str) -> Cow<'_, str> {
    match encoding_span(src) {
        Some((start, end)) if &src[start..end] != "UTF-8" => {
            Cow::Owned([&src[..start], "UTF-8", &src[end..]].concat())
        }
        _ => Cow::Borrowed(src),
    }
}

/// encoding_span returns the span of the encoding name in the XML
/// declaration src starts with.
fn encoding_span(src: &str) -> Option<(usize, usize)> {
    if !src.starts_with("<?xml") {
        return None;
    }
    let end = src.find("?>")?;
    let b = &src.as_bytes()[..end];
    let skip = |mut j: usize| {
        while b.get(j).is_some_and(|&c| is_space(c)) {
            j += 1;
        }
        j
    };
    let j = skip(src[..end].find("encoding")? + "encoding".len());
    if b.get(j) != Some(&b'=') {
        return None;
    }
    let j = skip(j + 1);
    let q = *b.get(j).filter(|&&q| q == b'"' || q == b'\'')?;
    let k = b[j + 1..].iter().position(|&c| c == q)?;
    Some((j + 1, j + 1 + k))
}
