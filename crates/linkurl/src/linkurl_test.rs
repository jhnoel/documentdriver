use crate::*;

/// RFC 3986 section 3.1 row by row: a letter, then letters, digits, +, -
/// or ., before the first colon.
#[test]
fn scheme_rows() {
    for (s, want) in [
        ("https://a/", Some("https")),
        ("HTTP://A", Some("HTTP")),
        ("mailto:a@b", Some("mailto")),
        ("svn+ssh://x", Some("svn+ssh")),
        ("a.b-c:x", Some("a.b-c")),
        ("C:\\x", Some("C")),
        ("c:/x", Some("c")),
        ("", None),
        (":x", None),
        ("1http://x", None),
        ("a/b:c", None),
        ("\\\\srv\\x", None),
        ("../sibling.vsdx", None),
        ("sibling.docx", None),
        (" https://a/", None),
        ("java\tscript:x", None),
        ("#frag", None),
        ("é:x", None),
        ("\u{212a}a:x", None),
    ] {
        assert_eq!(scheme(s).as_deref(), want, "{s:?}");
    }
}

/// The one list (http, https, mailto, tel, any case); a target with no
/// scheme (relative, drive, UNC) is refused, as is every other scheme and
/// a control character anywhere.
#[test]
fn allowed_rows() {
    for s in [
        "https://a/",
        "http://a/b?c=1#d",
        "HTTPS://A/",
        "HtTpS:x",
        "mailto:a@b",
        "MailTo:a@b",
        "tel:1",
        "tel:+1-555-0100",
        "  https://a/  ",
        "https://a/€",
    ] {
        assert!(allowed(s), "{s:?}");
    }
    for s in [
        "javascript:x",
        "JavaScript:x",
        " javascript:x",
        " JaVaScRiPt:x",
        "data:x",
        "file:///x",
        "vbscript:x",
        "ftp://a/",
        "httpx://a/",
        "C:\\x",
        "c:/x",
        "\\\\srv\\x",
        "../sibling.vsdx",
        "sibling.docx",
        "/abs/x",
        "//host/x",
        "#frag",
        "",
        "https://a/\x01",
        "https://a/\x7f",
        "https://a/\u{85}",
        "\thttps://a/",
        "java\tscript:x",
        "java\nscript:x",
    ] {
        assert!(!allowed(s), "{s:?}");
    }
    assert_eq!(schemes(), ["http", "https", "mailto", "tel"]);
}
