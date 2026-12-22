use super::*;

#[test]
fn read_xfrm_strict() {
    let read = |s: &str| {
        read_xfrm(parse(&format!(
            r#"<a:xfrm xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"{s}"#
        )))
    };
    let want = StoredXfrm {
        x: EMU(1),
        y: EMU(2),
        w: EMU(3),
        h: EMU(4),
        ..Default::default()
    };
    assert_eq!(
        read(r#"><a:off x="1" y="2"/><a:ext cx="3" cy="4"/></a:xfrm>"#).unwrap(),
        want
    );
    let want = StoredXfrm {
        x: EMU(-1),
        rot: Angle(5400000),
        flip_h: true,
        flip_v: true,
        ..want
    };
    let s = r#" rot="5400000" flipH="1" flipV="true"><a:off x="-1" y="2"/><a:ext cx="3" cy="4"/></a:xfrm>"#;
    assert_eq!(read(s).unwrap(), want);
    for (s, want) in [
        (
            r#"><a:off x="notanumber" y="2"/><a:ext cx="3" cy="4"/></a:xfrm>"#,
            r#"a:off@x="notanumber": not an integer"#,
        ),
        (
            r#"><a:off x="1.5" y="2"/><a:ext cx="3" cy="4"/></a:xfrm>"#,
            "not an integer",
        ),
        (
            r#"><a:off y="2"/><a:ext cx="3" cy="4"/></a:xfrm>"#,
            "a:off@x is not written",
        ),
        (r#"><a:ext cx="3" cy="4"/></a:xfrm>"#, "has no a:off"),
        (
            r#" rot="x"><a:off x="1" y="2"/><a:ext cx="3" cy="4"/></a:xfrm>"#,
            r#"rot="x""#,
        ),
        (
            r#" flipH="yes"><a:off x="1" y="2"/><a:ext cx="3" cy="4"/></a:xfrm>"#,
            "not an xsd:boolean",
        ),
        (
            r#"><a:off x="1" y="2"/><a:ext cx="-3" cy="4"/></a:xfrm>"#,
            "negative extent",
        ),
    ] {
        let err = read(s).unwrap_err().to_string();
        assert!(err.contains(want), "{s}: {err}");
    }
}

#[test]
fn transform_is_inherited_only_when_absent() {
    let sp = |xfrm: &str| {
        parse(&format!(
            r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr>{xfrm}</p:spPr></p:sp>"#
        ))
    };
    let layout = sp(r#"<a:xfrm><a:off x="10" y="20"/><a:ext cx="30" cy="40"/></a:xfrm>"#);
    let broken = sp(r#"<a:xfrm><a:off x="bad" y="20"/><a:ext cx="30" cy="40"/></a:xfrm>"#);
    let read = |slide| {
        let link = |elem, origin: &str| Link {
            elem: Some(elem),
            origin: origin.into(),
        };
        read_transform(
            &[link(slide, FROM_SLIDE), link(layout, FROM_LAYOUT)],
            root(),
            None,
        )
        .box_()
    };
    let b = read(sp(""));
    assert_eq!(
        (b.get().unwrap().x, b.origin().as_str()),
        (10.0, FROM_LAYOUT)
    );
    let b = read(broken);
    assert!(!b.ok() && b.reason().contains("not an integer"));
    let b = read_transform(&[], root(), None).box_();
    assert_eq!(
        b.reason(),
        "no transform stored on the object or its placeholders"
    );
}

#[test]
fn val_zero_is_absent() {
    let v = Val::<i64>::default();
    assert!(!v.ok() && !v.reason().is_empty());
    let g = got(&0, FROM_SPEC_DFLT);
    assert!(g.ok() && g.origin() == FROM_SPEC_DFLT && g.reason().is_empty());
}

#[test]
fn percent() {
    for (s, want) in [
        ("50000", 50000),
        ("-1", -1),
        ("12.5%", 12500),
        ("-3%", -3000),
        ("0.001%", 1),
    ] {
        assert_eq!(parse_percent(s).unwrap(), want, "{s}");
    }
    for s in [
        "",
        "%",
        "5.%",
        ".5%",
        "+5%",
        "1e2%",
        "0.0001%",
        "2147484%",
        "2147483648",
        "5 %",
    ] {
        let want = format!("{s:?} is not an ST_Percentage (1000ths of a percent)");
        assert_eq!(parse_percent(s).unwrap_err().to_string(), want);
    }
}

#[test]
fn sniff_raster_images() {
    assert_eq!(sniff_image(b"\x89PNG\r\n\x1a\n"), "png");
    assert_eq!(sniff_image(&[0xFF, 0xD8, 0xFF, 0xE0]), "jpeg");
    assert_eq!(sniff_image(b"GIF89a"), "gif");
    let m = read_media(b"GIF89a");
    assert!(
        !m.has_px && m.px_reason.starts_with("the gif header does not decode: "),
        "{}",
        m.px_reason
    );
}

/// The cells of a table with spans that stay inside its grid, and the
/// reasons why others are not read.
#[test]
fn table_cells() {
    let read = |rows: &str| {
        read_table(parse(&format!(
            r#"<a:tbl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:tblGrid><a:gridCol w="5"/><a:gridCol w="6"/></a:tblGrid>{rows}</a:tbl>"#
        )))
    };
    let t = read(r#"<a:tr h="7"><a:tc gridSpan="2"><a:txBody/></a:tc><a:tc hMerge="1"/></a:tr>"#);
    assert_eq!((t.cols, t.rows), (vec![EMU(5), EMU(6)], vec![EMU(7)]));
    assert!(t.cells_err.is_none() && t.cells[0][0].grid_span == 2 && t.cells[0][1].merged());
    assert!(t.cells[0][0].body.is_some() && t.cells[0][1].body.is_none());
    for (rows, want) in [
        (
            r#"<a:tr h="7"><a:tc/></a:tr>"#,
            "row 1 has 1 cells for 2 grid columns",
        ),
        (
            r#"<a:tr h="7"><a:tc/><a:x/></a:tr>"#,
            "row 1 holds <a:x>, not a cell",
        ),
        (
            r#"<a:tr h="7"><a:tc/><a:tc gridSpan="2"/></a:tr>"#,
            "row 1 cell 2: gridSpan 2 reaches past the 2 grid columns",
        ),
        (
            r#"<a:tr h="7"><a:tc rowSpan="2"/><a:tc/></a:tr>"#,
            "row 1 cell 1: rowSpan 2 reaches past the 1 rows",
        ),
        (
            r#"<a:tr h="7"><a:tc rowSpan="0"/><a:tc/></a:tr>"#,
            "row 1 cell 1: rowSpan 0 is not positive",
        ),
    ] {
        let err = read(rows).cells_err.unwrap();
        assert!(err.is(&err_table_grid()));
        assert_eq!(err.to_string(), format!("{}: {want}", err_table_grid()));
    }
}
