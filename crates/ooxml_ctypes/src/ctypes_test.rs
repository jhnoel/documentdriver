use crate::*;
use std::collections::HashSet;

fn entries() -> impl Iterator<Item = &'static Entry> {
    content_types().iter().chain(rel_types())
}

#[test]
fn tables_well_formed() {
    assert!(!content_types().is_empty() && !rel_types().is_empty());
    let mut names = HashSet::new();
    let mut known = HashSet::new();
    for e in entries() {
        assert!(
            !e.name.is_empty()
                && !e.value.is_empty()
                && !e.source.is_empty()
                && e.sha256.len() == 64,
            "{e:?}"
        );
        assert_eq!(
            e.word + e.power_point + e.excel + e.visio,
            e.files,
            "{}",
            e.name
        );
        assert!(names.insert(e.name), "duplicate name {}", e.name);
        known.insert(e.value);
    }
    for t in targets() {
        assert!(
            known.contains(t.rel) && known.contains(t.content_type),
            "{t:?}"
        );
        assert_eq!(t.word + t.power_point + t.excel + t.visio, t.files, "{t:?}");
    }
}

#[test]
fn expected_types() {
    assert_eq!(
        expected_content_types(REL_SLIDE_LAYOUT),
        [CT_PRESENTATIONML_SLIDE_LAYOUT]
    );
    assert!(expected_content_types("urn:nonsense").is_empty());
}

/// Evidence from Excel files alone never widens what docx and pptx accept:
/// the styles relationship targets a spreadsheetml styles part in
/// workbooks, which a Word package must not be allowed.
#[test]
fn expected_types_word_and_powerpoint() {
    let got = expected_content_types(REL_STYLES);
    assert!(
        got.contains(&CT_WORDPROCESSINGML_STYLES) && !got.contains(&CT_SPREADSHEETML_STYLES),
        "{got:?}"
    );
    assert!(expected_content_types(REL_WORKSHEET).is_empty());
}

#[test]
fn is_and_rebase() {
    let strict = "http://purl.oclc.org/ooxml/officeDocument/relationships/slideLayout";
    assert!(is(REL_SLIDE_LAYOUT, REL_SLIDE_LAYOUT) && is(strict, REL_SLIDE_LAYOUT));
    assert!(
        !is(REL_SLIDE, REL_SLIDE_LAYOUT)
            && !is(REL_SLIDE_LAYOUT, REL_SLIDE)
            && !is("slide", REL_SLIDE)
    );
    assert_eq!(
        rebase(strict, REL_IMAGE).as_deref(),
        Some("http://purl.oclc.org/ooxml/officeDocument/relationships/image")
    );
    assert_eq!(rebase("slideLayout", REL_IMAGE), None);
    assert!(REL_IMAGE.starts_with("http://"));
}

/// The Visio entries the vsdx create template needs, each seen in at least
/// two Visio-authored corpus files, and the properties types Visio shares
/// with the other products.
#[test]
fn visio_types() {
    let find = |v: &str| {
        entries()
            .find(|e| e.value == v)
            .unwrap_or_else(|| panic!("{v} is missing"))
    };
    for v in [
        CTMS_VISIO_DRAWING_MAIN,
        CTMS_VISIO_DRAWING_MACRO_ENABLED_MAIN,
        CTMS_VISIO_PAGES,
        CTMS_VISIO_PAGE,
        CTMS_VISIO_MASTERS,
        CTMS_VISIO_MASTER,
        CTMS_VISIO_WINDOWS,
        REL_DOCUMENT,
        REL_PAGES,
        REL_PAGE,
        REL_MASTERS,
        REL_MASTER,
        REL_WINDOWS,
    ] {
        let e = find(v);
        assert!(e.visio >= 2 && e.source.starts_with("vsdx-repos/"), "{e:?}");
    }
    for v in [
        CT_PACKAGE_CORE_PROPERTIES,
        CT_EXTENDED_PROPERTIES,
        CT_CUSTOM_PROPERTIES,
        REL_METADATA_CORE_PROPERTIES,
        REL_EXTENDED_PROPERTIES,
        REL_CUSTOM_PROPERTIES,
    ] {
        find(v);
    }
}

#[test]
fn formats() {
    assert_eq!(format_of(CTMS_VISIO_DRAWING_MAIN), Some("vsdx"));
    assert!(
        main_formats()
            .iter()
            .all(|m| format_of(m.content_type) == Some(m.format))
    );
    assert_eq!(format_of("text/plain"), None);
}
