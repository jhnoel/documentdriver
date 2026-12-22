/// Declares the files of the package: the fonts and their licences.
macro_rules! embed {
    (fonts: $($font:literal),*; licences: $($licence:literal),*;) => {
        /// FONTS is the embedded fonts by name.
        #[cfg(not(feature = "external"))]
        static FONTS: &[(&str, &[u8])] =
            &[$(($font, include_bytes!(concat!("../fonts/", $font)))),*];

        /// FONTS is the size of each font by name; the program does not
        /// hold their bytes.
        #[cfg(feature = "external")]
        static FONTS: &[(&str, usize)] =
            &[$(($font, include_bytes!(concat!("../fonts/", $font)).len())),*];

        /// LICENCES is the fonts' licences by name.
        static LICENCES: &[(&str, &[u8])] =
            &[$(($licence, include_bytes!(concat!("../fonts/", $licence)))),*];
    };
}

embed! {
    fonts:
        "Carlito-Bold.ttf",
        "Carlito-BoldItalic.ttf",
        "Carlito-Italic.ttf",
        "Carlito-Regular.ttf",
        "DejaVuSans.ttf",
        "LiberationSans-Bold.ttf",
        "LiberationSans-BoldItalic.ttf",
        "LiberationSans-Italic.ttf",
        "LiberationSans-Regular.ttf",
        "LiberationSerif-Bold.ttf",
        "LiberationSerif-BoldItalic.ttf",
        "LiberationSerif-Italic.ttf",
        "LiberationSerif-Regular.ttf";
    licences: "LICENSE-DejaVu.txt", "OFL.txt";
}

/// font returns the bytes of an entry of FONTS.
#[cfg(not(feature = "external"))]
fn font((_, bytes): &(&str, &'static [u8])) -> &'static [u8] {
    bytes
}

/// font reads an entry of FONTS from /fonts. A font that is missing there,
/// or is another file, ends the program: text measured or drawn without it
/// would be wrong, and no caller expects that. The SDK gives the program
/// its fonts, and reports itself when it has none to give.
#[cfg(feature = "external")]
fn font((name, size): &(&str, usize)) -> &'static [u8] {
    match std::fs::read(format!("/fonts/{name}")) {
        Ok(b) if b.len() == *size => Vec::leak(b),
        Ok(b) => panic!(
            "/fonts/{name} is not this version's font: it has {} bytes, not {size}",
            b.len()
        ),
        Err(e) => {
            panic!("this build has no fonts of its own, and /fonts/{name} cannot be read: {e}")
        }
    }
}

/// Bytes returns the bytes of the font or licence file name
/// (LiberationSans-Bold.ttf).
pub fn bytes(name: &str) -> gostd::Result<&'static [u8]> {
    if let Some(f) = LICENCES.iter().find(|f| f.0 == name) {
        return Ok(f.1);
    }
    match FONTS.iter().find(|f| f.0 == name) {
        Some(f) => Ok(font(f)),
        None => {
            let err = std::io::Error::new(std::io::ErrorKind::NotFound, "file does not exist");
            Err(gostd::errors::path_error("open", name, err))
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_by_name() {
        assert!(super::bytes("OFL.txt").is_ok_and(|b| !b.is_empty()));
        let err = super::bytes("Arial.ttf").unwrap_err();
        assert_eq!(err.to_string(), "open Arial.ttf: file does not exist");
    }
}
