use crate::*;
use gostd::errors;
use std::rc::Rc;

/// The theme part of fixture V19 (see its PROVENANCE.md), with every
/// scheme id 33 replaced by `id`, accent1 and the first varColor1 by
/// `accent` and vt:bkgnd by `bkgnd`.
fn fixture_xml(id: i64, accent: &str, bkgnd: &str) -> String {
    let mut s = include_str!("../../../testdata/vsdx/v19-theme/visio/theme/theme1.xml")
        .replace(r#"schemeEnum="33""#, &format!(r#"schemeEnum="{id}""#));
    for (tag, old, new) in [
        ("a:accent1", "5B9BD5", accent),
        ("vt:varColor1", "5B9BD5", accent),
        ("vt:bkgnd", "FFFFFF", bkgnd),
    ] {
        let el = |hex: &str| format!(r#"<{tag}><a:srgbClr val="{hex}"/>"#);
        assert!(s.contains(&el(old)), "fixture theme has no {}", el(old));
        s = s.replacen(&el(old), &el(new), 1);
    }
    s
}

/// Parses a theme part.
fn parsed(xml: &str) -> gostd::Result<Rc<Theme>> {
    parse(ooxml_tree::parse(xml.as_bytes())?.root())
}

/// Evaluates `p` for a shape whose theme indexes are `id` and whose quick
/// style colours and matrices are `qs`, but for the cells in `over`; the
/// cells not named are 0.
fn eval(
    t: Option<&Theme>,
    p: &str,
    id: i64,
    qs: i64,
    over: &[(&str, i64)],
    root: bool,
    connector: bool,
) -> gostd::Result<String> {
    let index = |name: &str| {
        if let Some(&(_, v)) = over.iter().find(|(n, _)| *n == name) {
            return Ok(v);
        }
        Ok(match name {
            CELL_THEME_INDEX | CELL_COLOR_SCHEME | CELL_EFFECT_SCHEME | CELL_CONN_SCHEME
            | CELL_FONT_SCHEME => id,
            CELL_QS_LINE_COLOR | CELL_QS_FILL_COLOR | CELL_QS_FONT_COLOR | CELL_QS_LINE_MATRIX
            | CELL_QS_FILL_MATRIX | CELL_QS_FONT_MATRIX => qs,
            _ => 0,
        })
    };
    let root = |p: &str| match p {
        LINE_WEIGHT if root => Ok("0.01041666666666667".to_string()),
        LINE_PATTERN | FILL_PATTERN if root => Ok("1".to_string()),
        LATIN_FONT if root => Ok("Calibri".to_string()),
        _ => Err(errors::new("not stored")),
    };
    value(
        t,
        p,
        &Context {
            index: &index,
            root: &root,
            connector,
        },
    )
}

/// One row per rule of docs/vsdx-design.md (Theme resolution); the sources
/// of the values are in the Go test.
#[test]
fn values() {
    let blue = parsed(&fixture_xml(33, "5B9BD5", "FFFFFF")).unwrap();
    let drawing = parsed(&fixture_xml(59, "4672C4", "FFFFFF")).unwrap();
    let dark = parsed(&fixture_xml(33, "5B9BD5", "202020")).unwrap();
    let (b, d, k) = (Some(&*blue), Some(&*drawing), Some(&*dark));
    type Row<'a> = (
        &'a str,
        Option<&'a Theme>,
        &'a str,
        i64,
        i64,
        &'a [(&'a str, i64)],
        bool,
        Result<&'a str, &'a str>,
    );
    let rows: &[Row] = &[
        (
            "fill matrix 100",
            b,
            FILL_COLOR,
            33,
            100,
            &[],
            false,
            Ok("#5B9BD5"),
        ),
        (
            "line colour 100",
            b,
            LINE_COLOR,
            33,
            100,
            &[],
            false,
            Ok("#C8C8C8"),
        ),
        (
            "line weight 100",
            b,
            LINE_WEIGHT,
            33,
            100,
            &[],
            false,
            Ok("0.003472222222222222"),
        ),
        (
            "text colour 100",
            b,
            TEXT_COLOR,
            33,
            100,
            &[],
            false,
            Ok("#FEFFFF"),
        ),
        (
            "latin face",
            b,
            LATIN_FONT,
            33,
            100,
            &[],
            false,
            Ok("Calibri"),
        ),
        (
            "line colour 102",
            d,
            LINE_COLOR,
            59,
            102,
            &[],
            false,
            Ok("#31528F"),
        ),
        (
            "line weight 102",
            d,
            LINE_WEIGHT,
            59,
            102,
            &[],
            false,
            Ok("0.010416666666666666"),
        ),
        (
            "text colour 102",
            d,
            TEXT_COLOR,
            59,
            102,
            &[],
            false,
            Ok("#FEFFFF"),
        ),
        (
            "line colour 101",
            d,
            LINE_COLOR,
            59,
            101,
            &[],
            false,
            Ok("#3D64AC"),
        ),
        (
            "text colour 101",
            d,
            TEXT_COLOR,
            59,
            101,
            &[],
            false,
            Ok("#3D64AC"),
        ),
        (
            "fill colour 101 in scheme 1",
            b,
            FILL_COLOR,
            33,
            4,
            &[(CELL_QS_FILL_COLOR, 101), (CELL_VAR_COLOR, 1)],
            false,
            Ok("#B43500"),
        ),
        (
            "fill pattern of solidFill",
            b,
            FILL_PATTERN,
            33,
            4,
            &[],
            false,
            Ok("1"),
        ),
        (
            "line pattern of solid ln",
            b,
            LINE_PATTERN,
            33,
            4,
            &[],
            false,
            Ok("1"),
        ),
        (
            "connector dash",
            b,
            LINE_PATTERN,
            33,
            2,
            &[],
            true,
            Err("dash sysDash not derived"),
        ),
        (
            "connector by type 3",
            b,
            LINE_WEIGHT,
            33,
            3,
            &[(CELL_QS_TYPE, 3)],
            false,
            Ok("0.027777777777777776"),
        ),
        (
            "effect by type 1",
            b,
            LINE_WEIGHT,
            33,
            3,
            &[(CELL_QS_TYPE, 1)],
            true,
            Ok("0.010416666666666666"),
        ),
        (
            "no theme fill",
            None,
            FILL_COLOR,
            0,
            0,
            &[],
            false,
            Ok("#96AFCF"),
        ),
        (
            "no theme line",
            None,
            LINE_COLOR,
            0,
            0,
            &[],
            false,
            Ok("#1F477D"),
        ),
        (
            "no theme text",
            None,
            TEXT_COLOR,
            0,
            0,
            &[],
            false,
            Ok("#000000"),
        ),
        (
            "no theme weight",
            b,
            LINE_WEIGHT,
            0,
            0,
            &[],
            false,
            Ok("0.01041666666666667"),
        ),
        (
            "one index 0",
            b,
            FILL_COLOR,
            33,
            100,
            &[(CELL_FONT_SCHEME, 0)],
            false,
            Ok("#96AFCF"),
        ),
        (
            "matrix 0 weight",
            b,
            LINE_WEIGHT,
            33,
            0,
            &[],
            false,
            Ok("0.01041666666666667"),
        ),
        (
            "contrasting variation",
            b,
            FILL_COLOR,
            33,
            100,
            &[(CELL_QS_VARIATION, 8)],
            false,
            Ok("#5B9BD5"),
        ),
        (
            "variation on dark",
            k,
            TEXT_COLOR,
            33,
            1,
            &[(CELL_QS_FONT_COLOR, 0), (CELL_QS_VARIATION, 2)],
            false,
            Ok("#FFFFFF"),
        ),
        (
            "variation on light",
            b,
            TEXT_COLOR,
            33,
            100,
            &[(CELL_QS_VARIATION, 2)],
            false,
            Err("contrast colour"),
        ),
        (
            "tint",
            b,
            LINE_COLOR,
            33,
            1,
            &[],
            false,
            Err("colour modifier tint not derived"),
        ),
        (
            "gradient fill",
            b,
            FILL_COLOR,
            33,
            3,
            &[],
            false,
            Err("fill style gradFill not derived"),
        ),
        (
            "colour slot 200",
            b,
            FILL_COLOR,
            33,
            4,
            &[(CELL_QS_FILL_COLOR, 200)],
            false,
            Err("QuickStyleFillColor 200 not derived"),
        ),
        (
            "custom colour scheme",
            b,
            FILL_COLOR,
            33,
            100,
            &[(CELL_COLOR_SCHEME, 65535)],
            false,
            Err("custom color scheme"),
        ),
        (
            "other colour scheme",
            b,
            FILL_COLOR,
            33,
            100,
            &[(CELL_COLOR_SCHEME, 40)],
            false,
            Err("color scheme 40 is not the theme part's (33)"),
        ),
        (
            "no theme part",
            None,
            FILL_COLOR,
            33,
            100,
            &[],
            false,
            Err("no theme part"),
        ),
        (
            "connector fill 4",
            b,
            FILL_COLOR,
            33,
            4,
            &[],
            true,
            Err("fill style 4 not in the theme part"),
        ),
    ];
    for &(name, t, p, id, qs, over, conn, want) in rows {
        match (eval(t, p, id, qs, over, true, conn), want) {
            (Ok(got), Ok(want)) => assert_eq!(got, want, "{name}"),
            (Err(e), Err(want)) => assert!(e.to_string().contains(want), "{name}: {e}"),
            (got, want) => panic!("{name}: {got:?}, want {want:?}"),
        }
    }
}

/// The shade arithmetic in linear light against cached values.
#[test]
fn shades() {
    for (hex, f, want) in [
        ("#4672C4", 0.5, "#31528F"),
        ("#4672C4", 0.75, "#3D64AC"),
        ("#FEFFFF", 0.58, "#C8C8C8"),
        ("#000000", 0.5, "#000000"),
        ("#FFFFFF", 1.0, "#FFFFFF"),
    ] {
        assert_eq!(shade(parse_hex(hex).unwrap(), f).hex(), want, "{hex} {f}");
    }
    assert_eq!(parse_hex("5B9BD5"), None);
}

/// Parts that are no theme, and one with no components.
#[test]
fn refuses() {
    let ns = "http://schemas.openxmlformats.org/drawingml/2006/main";
    assert!(parsed("<x/>").unwrap_err().is(&err_not_theme()));
    assert!(parsed(&format!(r#"<a:theme xmlns:a="{ns}"/>"#)).is_err());
    let t = parsed(&format!(
        r#"<a:theme xmlns:a="{ns}"><a:themeElements/></a:theme>"#
    ))
    .unwrap();
    for p in [
        FILL_COLOR,
        LINE_COLOR,
        TEXT_COLOR,
        LINE_WEIGHT,
        LINE_PATTERN,
        FILL_PATTERN,
        LATIN_FONT,
    ] {
        assert!(
            eval(Some(&t), p, 33, 100, &[], false, false).is_err(),
            "{p}"
        );
    }
}

/// A variation style index of 0 is an error naming it, not a panic.
#[test]
fn variation_style_index_zero() {
    let first = r#"varStyle fillIdx="4" lineIdx="4" effectIdx="4" fontIdx="4""#;
    let src = fixture_xml(33, "5B9BD5", "FFFFFF");
    assert!(src.contains(first));
    let t = parsed(&src.replacen(
        first,
        r#"varStyle fillIdx="0" lineIdx="0" effectIdx="0" fontIdx="0""#,
        1,
    ))
    .unwrap();
    for p in [
        FILL_COLOR,
        FILL_PATTERN,
        LINE_COLOR,
        LINE_WEIGHT,
        LINE_PATTERN,
        TEXT_COLOR,
    ] {
        let e = eval(Some(&t), p, 33, 100, &[], false, false)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("variation style index 0 not derived"),
            "{p}: {e}"
        );
    }
}
