/// ImageMIME returns the media type read labels an image part with in its
/// asset manifest, by the part name's extension
/// (after the last ".", ASCII case-insensitive), and false for a part it
/// does not list as an asset.
///
/// These labels are read's output vocabulary, taken over from docxdriver
/// 0.5.2, not content types read from or written to a package; bmp and webp have no Office-authored source in the ctypes table,
/// so this file is exempt from TestContentTypesFromTable.
pub fn image_mime(part: &str) -> Option<&'static str> {
    match image_ext(part).as_str() {
        "png" => Some(ooxml_ctypes::CT_IMAGE_PNG),
        "jpg" | "jpeg" => Some(ooxml_ctypes::CT_IMAGE_JPEG),
        "gif" => Some(ooxml_ctypes::CT_IMAGE_GIF),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "svg" => Some(ooxml_ctypes::CT_IMAGE_SVG_XML),
        _ => None,
    }
}

/// ImageExt is the lowercased text after the last "." of a part name (the
/// whole name when it has none), as docxdriver takes an asset's extension.
pub fn image_ext(part: &str) -> String {
    ascii::lower(part.rsplit_once('.').map_or(part, |(_, ext)| ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_types() {
        for (part, want) in [
            ("word/media/a.PNG", Some("image/png")),
            ("x.jpg", Some("image/jpeg")),
            ("x.JPEG", Some("image/jpeg")),
            ("a.b.svg", Some("image/svg+xml")),
            ("x.webp", Some("image/webp")),
            ("x.bmp", Some("image/bmp")),
            ("x.gif", Some("image/gif")),
            ("x.emf", None),
            ("png", Some("image/png")),
            ("word/media.png/x", None),
        ] {
            assert_eq!(image_mime(part), want, "{part}");
        }
        assert_eq!(image_ext("a/B.PnG"), "png");
        assert_eq!(image_ext("x.\u{130}"), "\u{130}");
    }
}
