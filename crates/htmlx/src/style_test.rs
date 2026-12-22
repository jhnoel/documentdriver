use crate::*;

/// Records the style_decls rows: sorted by name, a later
/// duplicate replaces an earlier one, url( is refused and names lower-case.
#[test]
fn declarations() {
    for (css, want) in [
        (
            "font-size:12pt; color:#FF0000",
            &[("color", "#FF0000"), ("font-size", "12pt")][..],
        ),
        ("color:#00FF00; color:#FF0000", &[("color", "#FF0000")]),
        (
            "FONT-SIZE:12pt; CoLoR:#FF0000",
            &[("color", "#FF0000"), ("font-size", "12pt")],
        ),
        ("color:unset; font-size:12pt", &[("font-size", "12pt")]),
        ("", &[]),
        (" ; ; ", &[]),
    ] {
        let got = style_decls(css).unwrap();
        let got: Vec<_> = got
            .iter()
            .map(|d| (d.name.as_str(), d.value.as_str()))
            .collect();
        assert_eq!(got, want, "{css:?}");
    }
}

/// Records the style_decls refusals.
#[test]
fn refusals() {
    for (css, want) in [
        (
            "background:url(http://example.com/x.png)",
            "unsupported CSS value",
        ),
        ("background:URL(x)", "unsupported CSS value"),
        ("color:red!important", "unsupported CSS value"),
        ("color:<red>", "unsupported CSS value"),
        ("color:a\u{85}b", "unsupported CSS value"),
        ("color:", "unsupported CSS value"),
        ("color", "CSS declarations require property: value"),
    ] {
        assert_eq!(style_decls(css).unwrap_err().to_string(), want, "{css:?}");
    }
}
