use ooxml_xmlscan::*;

/// s in UTF-16 with its byte order mark.
fn in_utf16(s: &str, bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    let units = std::iter::once(0xFEFF).chain(s.encode_utf16());
    units.flat_map(bytes).collect()
}

/// Both byte orders are decoded; text without the mark or not well formed
/// is not.
#[test]
fn decode() {
    for s in ["", "a", "<a>hé €\u{1F600}\u{FFFD}</a>\r\n"] {
        for bytes in [u16::to_le_bytes, u16::to_be_bytes] {
            let src = in_utf16(s, bytes);
            assert!(is_utf16(&src));
            assert_eq!(decode_utf16(&src).as_deref(), Some(s));
            assert_eq!(utf16_size(&src), Some(s.len()));
        }
    }
    for src in [
        &b""[..],
        b"\xFF",
        b"a\0",
        b"<a/>",
        b"\xEF\xBB\xBF<a/>",
        b"\xFF\xFEa",
        b"\xFE\xFF\0a\0",
        b"\xFF\xFE\0\xD8",
        b"\xFF\xFE\0\xDC",
        b"\xFF\xFE\0\xDC\0\xD8",
        b"\xFE\xFF\xD8\0\0a",
    ] {
        assert_eq!(
            (decode_utf16(src), utf16_size(src)),
            (None, None),
            "{src:?}"
        );
    }
}

/// Only the encoding's name changes, and only in a declaration.
#[test]
fn declare() {
    for (src, want) in [
        (
            "<?xml version=\"1.0\" encoding=\"UTF-16\"?><a/>",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><a/>",
        ),
        (
            "<?xml version='1.0' encoding = 'utf-16le' standalone='yes'?><a/>",
            "<?xml version='1.0' encoding = 'UTF-8' standalone='yes'?><a/>",
        ),
    ] {
        assert_eq!(declare_utf8(src), want);
    }
    for src in [
        "<?xml version=\"1.0\"?><a encoding=\"UTF-16\"/>",
        "<a encoding=\"UTF-16\"/>",
        "<?xml encoding",
        "<?xml encoding?>",
        "<?xml encoding=é?>",
        "<?xml encoding=\"UTF-16?>",
    ] {
        assert_eq!(declare_utf8(src), src);
    }
}
