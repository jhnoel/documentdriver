/// Declares files as the embedded files with these names.
macro_rules! embed {
    ($($name:literal),* $(,)?) => {
        /// files are the embedded fonts and their licences by name.
        static FILES: &[(&str, &[u8])] =
            &[$(($name, include_bytes!(concat!("../fonts/", $name)))),*];
    };
}

#[cfg(not(feature = "external"))]
embed! {
    "Carlito-Bold.ttf",
    "Carlito-BoldItalic.ttf",
    "Carlito-Italic.ttf",
    "Carlito-Regular.ttf",
    "DejaVuSans.ttf",
    "LICENSE-DejaVu.txt",
    "LiberationSans-Bold.ttf",
    "LiberationSans-BoldItalic.ttf",
    "LiberationSans-Italic.ttf",
    "LiberationSans-Regular.ttf",
    "LiberationSerif-Bold.ttf",
    "LiberationSerif-BoldItalic.ttf",
    "LiberationSerif-Italic.ttf",
    "LiberationSerif-Regular.ttf",
    "OFL.txt",
}

#[cfg(feature = "external")]
embed! { "LICENSE-DejaVu.txt", "OFL.txt" }

/// Reads the font file name from /fonts. A font that is missing there ends
/// the program: text measured or drawn without it would be wrong, and no
/// caller expects a font to be missing.
#[cfg(feature = "external")]
fn external(name: &str) -> &'static [u8] {
    match std::fs::read(format!("/fonts/{name}")) {
        Ok(b) => Vec::leak(b),
        Err(e) => panic!("this build has no fonts of its own, and /fonts/{name} cannot be read: {e}"),
    }
}

/// Bytes returns the bytes of the embedded font file name
/// (LiberationSans-Bold.ttf).
pub fn bytes(name: &str) -> gostd::Result<&'static [u8]> {
    #[cfg(feature = "external")]
    if name.ends_with(".ttf") {
        return Ok(external(name));
    }
    match FILES.iter().find(|f| f.0 == name) {
        Some(f) => Ok(f.1),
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
