use crate::util_test::*;
use crate::*;
use gostd::flate::err_unexpected_eof;
use gostd::zip::{err_algorithm, err_format};
use gostd::{Error, ErrorValue};

const TYPES: &str =
    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#;

/// A file that is not a zip package is an OpenError whose explanation
/// names an OLE compound file when it is one, without the package prefix.
/// A limit tripping is a LimitError that still matches ErrLimit.
#[test]
fn open_error_explain() {
    let mut compound = COMPOUND_MAGIC.to_vec();
    compound.resize(512, 0);
    for (data, want) in [
        (&compound[..], "OLE compound file"),
        (b"short", "not a zip package"),
        (b"", "not a zip package"),
    ] {
        let err = open_bytes(data, Limits::default()).err().unwrap();
        let why = explained::<OpenError>(&err);
        assert!(why.contains(want) && !why.contains("opc:"), "{why}");
        assert!(err.to_string().starts_with("opc: (in memory): "), "{err}");
    }
    let err = Error::of(limitf("3 zip entries (limit 2)"));
    assert!(err.is(&err_limit()));
    assert_eq!(
        explained::<LimitError>(&err),
        "the package exceeds a safety limit: 3 zip entries (limit 2)"
    );
}

/// A part that is not well formed, or whose reading trips a limit, is a
/// PartError whose explanation names the part and says what is wrong.
#[test]
fn part_error_explain() {
    let big = format!("<a>{}</a>", " ".repeat(100));
    let data = zip_of(&[
        ("[Content_Types].xml", TYPES),
        ("a.xml", "<a>\n<b>&bad;</b></a>"),
        ("big.xml", &big),
    ]);
    let p = open_bytes(
        &data,
        Limits {
            max_part_size: 90,
            ..Limits::default()
        },
    )
    .unwrap();
    for (part, want, limit) in [
        (
            "/a.xml",
            "/a.xml is not well-formed XML (line 2: invalid or undefined reference)",
            false,
        ),
        (
            "/big.xml",
            "/big.xml cannot be read: the package exceeds a safety limit: ",
            true,
        ),
    ] {
        let err = p.part(part).unwrap().tree().err().unwrap();
        let why = explained::<PartError>(&err);
        assert!(
            why.starts_with(want) && !why.contains("offset") && !why.contains("opc:"),
            "{why}"
        );
        assert!(
            err.to_string().starts_with(&format!("opc: {part}: ")),
            "{err}"
        );
        assert_eq!(err.is(&err_limit()), limit);
    }
}

/// An open failure that is neither a compound file nor a zip format error
/// is worded by its cause.
#[test]
fn open_error_causes() {
    for (err, want) in [
        (err_format(), "the file is not a zip package"),
        (
            err_algorithm(),
            "the package uses a zip compression method other than stored or deflated",
        ),
        (
            err_unexpected_eof(),
            "the file cannot be opened as a zip package",
        ),
    ] {
        let e = OpenError {
            name: "deck.pptx".into(),
            err,
            compound: false,
        };
        assert_eq!(e.explain().unwrap(), want);
    }
}

/// Each way a main part is unusable is a MainPartError with one wording,
/// naming the part with its leading slash.
#[test]
fn main_part_explain() {
    let p = open_mem(&zip_of(&[
        ("[Content_Types].xml", TYPES),
        ("w/bad.xml", "<a"),
        ("w/other.xml", "<x/>"),
        ("w/good.xml", "<document/>"),
    ]));
    let main = |name| {
        p.main_tree(name, "document", "document", &mut |n| {
            n.local() == "document"
        })
    };
    for (name, want) in [
        ("", "the package has no document part"),
        (
            "/w/missing.xml",
            "the package has no document part: its relationship names /w/missing.xml, which is not in the package",
        ),
        ("/w/bad.xml", "/w/bad.xml is not well-formed XML (line 1: "),
        ("/w/other.xml", "/w/other.xml has no document root"),
    ] {
        let why = explained::<MainPartError>(&main(name).err().unwrap());
        assert!(
            why.starts_with(want) && !why.contains("opc:"),
            "{name}: {why}"
        );
    }
    assert_eq!(
        main("/w/good.xml").unwrap().root().unwrap().local(),
        "document"
    );
}
