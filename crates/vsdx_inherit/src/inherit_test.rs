use crate::themeval::*;
use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use vsdx_sheet::{indexed_row_cell, named_row_cell, shape_cell};

/// The formula forms stored documents have, and texts that are not one
/// whole THEMEVAL call.
#[test]
fn theme_val_formulas() {
    for (f, want) in [
        ("THEMEVAL()", Some(("", None))),
        (r#"THEMEVAL("FillColor")"#, Some(("FillColor", None))),
        (
            r#"THEMEVAL("LineColor",RGB(0,0,0))"#,
            Some(("LineColor", Some("RGB(0,0,0)"))),
        ),
        (
            r#"THEMEVAL("LineWeight",0.24PT)"#,
            Some(("LineWeight", Some("0.24PT"))),
        ),
        ("THEMEVAL(,\"é)\")", Some(("", Some("\"é)\"")))),
        ("THEMEVAL(3)", None),
        (r#"THEMEVAL("A",1)+THEMEVAL("B",2)"#, None),
        (r#"THEMEVAL("A",1))"#, None),
        (r#"THEMEVAL("A",)"#, None),
        (r#"THEMEVAL("")"#, None),
        (r#"THEMEVAL("A)"#, None),
        ("THEMEVAL(", None),
        (r#"THEMEGUARD(THEMEVAL("BackgroundColor")+1)"#, None),
        ("Inh", None),
    ] {
        let want = want.map(|(name, def)| ThemeVal {
            name: name.into(),
            def: def.unwrap_or_default().into(),
            has_default: def.is_some(),
        });
        assert_eq!(parse_theme_val(f), want, "{f}");
    }
}

/// THEMEVAL defaults: RGB literals and numbers with a known unit.
#[test]
fn theme_defaults() {
    for (def, want) in [
        ("RGB(0,0,0)", Some("#000000")),
        ("RGB(255, 128,1)", Some("#FF8001")),
        ("0.24PT", Some("0.003333333333333333")),
        ("0DT", Some("0")),
        ("-0", Some("-0")),
        ("+15", Some("15")),
        ("-1.5MM", Some("-0.05905511811023623")),
        ("1XX", None),
        ("-+1", None),
        ("RGB(256,0,0)", None),
        ("RGB(0,0)", None),
        ("Width*2", None),
        (r#""0.7 pt.""#, None),
    ] {
        assert_eq!(theme_default(def).ok().as_deref(), want, "{def}");
    }
    assert_eq!(font_default(r#""Arial""#).unwrap(), "Arial");
    for def in ["21", r#""A"B""#, r#"""#] {
        assert!(font_default(def).is_err(), "{def}");
    }
}

/// Theme index values are integers of 16 bits.
#[test]
fn index_values() {
    for (v, want) in [
        ("0", Some(0)),
        ("65535", Some(65535)),
        ("65536", None),
        ("-1", None),
        ("1.5", None),
        ("1e300", None),
        ("", None),
    ] {
        assert_eq!(index_value("ThemeIndex", v).ok(), want, "{v}");
    }
    assert_eq!(
        index_value("ThemeIndex", "x\"").unwrap_err().to_string(),
        r#"ThemeIndex "x\"" not derived"#
    );
}

/// The layer indexes of a LayerMember value.
#[test]
fn layer_members() {
    assert_eq!(
        member_tokens(" 0;2 ;;x").collect::<Vec<_>>(),
        ["0", "2", "x"]
    );
    assert_eq!((member_index("2"), member_index("x")), (Some(2), None));
}

/// The sheet of element `xml`.
fn sheet_of(xml: &str) -> Rc<vsdx_sheet::Sheet> {
    vsdx_sheet::index(ooxml_tree::parse(xml.as_bytes()).unwrap().root()).0
}

/// A resolver of a document whose line, fill and text styles all are
/// `styles`: each its id, its parent and its content.
fn resolver(styles: &[(u32, Option<u32>, &str)]) -> Rc<Resolver> {
    let doc = vsdx_doc::Document::default();
    doc.part.replace("/visio/document.xml".into());
    for &(id, parent, xml) in styles {
        let node =
            ooxml_tree::parse(format!("<StyleSheet ID='{id}'>{xml}</StyleSheet>").as_bytes())
                .unwrap()
                .root()
                .unwrap();
        let (up, has) = (parent.unwrap_or_default(), parent.is_some());
        let ss = vsdx_doc::StyleSheet {
            id,
            name: String::new(),
            name_u: String::new(),
            line_style: up,
            fill_style: up,
            text_style: up,
            has_line: has,
            has_fill: has,
            has_text: has,
            node,
        };
        doc.styles.borrow_mut().insert(id, Rc::new(ss));
    }
    new(&Rc::new(doc))
}

/// A shape of content `xml` and style `style` in every category.
fn shape(xml: &str, style: u32) -> Shape {
    Shape {
        sheet: RefCell::new(Some(sheet_of(&format!("<Shape>{xml}</Shape>")))),
        styles: Cell::new([style; 3]),
        has_style: Cell::new([true; 3]),
        ..Default::default()
    }
}

/// Cells come from the shape, then its style chain; a cycle and a chain
/// too long are one note each, and the cell is absent.
#[test]
fn style_chains() {
    let r = resolver(&[
        (0, None, "<Cell N='LineWeight' V='9'/>"),
        (3, Some(0), "<Cell N='LineColor' V='24'/>"),
        (5, Some(6), ""),
        (6, Some(5), ""),
    ]);
    let s = shape(
        "<Cell N='LinePattern' V='2'/><Cell N='PinX' V='1' F='Inh'/>",
        3,
    );
    let got = |s: &Shape, name: &'static str| {
        r.cell(Some(s), &shape_cell(name))
            .map(|(c, o)| (c.v.into_owned(), o))
    };
    let pair = |v: &str, o: &'static str| Some((v.to_string(), o));
    assert_eq!(got(&s, "LinePattern"), pair("2", LOCAL));
    assert_eq!(got(&s, "PinX"), pair("1", INHERITED));
    assert_eq!(got(&s, "LineColor"), pair("24", STYLE));
    assert_eq!(got(&s, "LineWeight"), pair("9", STYLE));
    assert_eq!(got(&s, "Width"), None);
    let cycle = shape("", 5);
    assert_eq!(
        (got(&cycle, "LineWeight"), got(&cycle, "LineColor")),
        (None, None)
    );
    let notes = r.notes();
    assert_eq!(
        (notes.len(), notes[0].reason.as_str()),
        (1, "style cycle 5 -> 6 -> 5")
    );

    let deep: Vec<_> = (0..40)
        .map(|i| {
            (
                i,
                (i < 39).then_some(i + 1),
                if i == 39 {
                    "<Cell N='LineWeight' V='9'/>"
                } else {
                    ""
                },
            )
        })
        .collect();
    let r = resolver(&deep);
    assert!(
        r.cell(Some(&shape("", 0)), &shape_cell("LineWeight"))
            .is_none()
    );
    assert!(
        r.notes().len() == 1
            && r.notes()[0]
                .reason
                .starts_with("style chain too deep 0 -> 1 ")
    );
}

/// A shape's rows merge with its text style's, and a deleted row goes.
#[test]
fn merged_rows() {
    let r = resolver(&[(
        0,
        None,
        "<Section N='Character'><Row IX='0'><Cell N='Size' V='1'/></Row><Row IX='1'><Cell N='Size' V='2'/></Row></Section>",
    )]);
    let s = shape(
        "<Section N='Character'><Row IX='1' Del='1'/><Row IX='2'><Cell N='Size' V='3'/></Row></Section>",
        0,
    );
    let row = |ix, origin| Row {
        key: indexed_row_cell("Character", -1, ix, ""),
        origin,
    };
    assert_eq!(
        r.rows(Some(&s), "Character"),
        [row(0, STYLE), row(2, LOCAL)]
    );
    assert!(r.rows(None, "Character").is_empty() && r.rows(Some(&s), "").is_empty());
}

/// A row its own sheet holds stays when a sheet below deletes it, in a
/// section of 3 rows as in one of 20,000, which a scan per row takes too
/// long for.
#[test]
fn own_rows_outlive_a_deletion_below() {
    for n in [3, 20_000] {
        let rows = |attr: &str| -> Vec<String> {
            (0..n).map(|i| format!("<Row N='R{i}'{attr}/>")).collect()
        };
        let sheet = |attr| {
            let body = rows(attr).concat();
            sheet_of(&format!(
                "<Shape><Section N='Property'>{body}</Section></Shape>"
            ))
        };
        let (own, below) = (sheet(""), sheet(" Del='1'"));
        let mut m = RowMerger {
            own_rows: own.rows("Property"),
            master_rows: below.rows("Property"),
            ..Default::default()
        };
        m.add(
            &m.master_rows.clone(),
            MASTER,
            &below,
            std::slice::from_ref(&own),
        );
        assert!(m.rows.is_empty() && m.blocked.is_empty());
        m.add(&m.own_rows.clone(), LOCAL, &own, &[]);
        assert_eq!(m.rows.len(), n);
    }
}

/// Merging past the map threshold gives what the short lists give.
#[test]
fn long_merges() {
    let rows = |from: i64, to: i64| -> Rc<vsdx_sheet::Sheet> {
        let body: String = (from..to)
            .map(|i| {
                format!(
                    "<Row N='R{i}'{}><Cell N='Value' V='{i}'/></Row>",
                    if i % 3 == 0 { " Del='1'" } else { "" }
                )
            })
            .collect();
        sheet_of(&format!(
            "<Shape><Section N='Property'>{body}</Section></Shape>"
        ))
    };
    let (own, below) = (rows(100, 300), rows(0, 200));
    let mut m = RowMerger {
        own_rows: own.rows("Property"),
        master_rows: below.rows("Property"),
        ..Default::default()
    };
    m.add(
        &below.rows("Property"),
        MASTER,
        &below,
        std::slice::from_ref(&own),
    );
    m.add(&own.rows("Property"), LOCAL, &own, &[]);
    let want: Vec<Row> = (0..300)
        .filter(|i| i % 3 != 0)
        .map(|i| Row {
            key: named_row_cell("Property", format!("R{i}"), ""),
            origin: if i < 100 { MASTER } else { LOCAL },
        })
        .collect();
    assert_eq!(m.rows, want);
    assert!(m.maps.is_some());
}
