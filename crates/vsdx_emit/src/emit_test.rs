//! The leaf tests of the Go package, against the golden files of
//! testdata/vsdx/create.
use crate::*;
use std::rc::Rc;
use vsdx_text::{Body, CharFormat, Formats, Para, ParaFormat, Run};

/// golden reads testdata/vsdx/create/name.
fn golden(name: &str) -> String {
    let path = format!(
        "{}/../../testdata/vsdx/create/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap()
}

/// text returns the text of XML that must have been written.
fn text(xml: gostd::Result<Vec<u8>>) -> String {
    String::from_utf8(xml.unwrap()).unwrap()
}

/// rect is a 2 by 1 rectangle with ID 1.
fn rect() -> Shape {
    Shape {
        id: 1,
        geom: "rect".into(),
        width: 2.0,
        height: 1.0,
        style: 3,
        ..Shape::default()
    }
}

/// glued is a connector end glued to point of target.
fn glued(x: f64, y: f64, target: u32, point: i64) -> End {
    End {
        x,
        y,
        glued: true,
        target,
        point,
    }
}

/// free is a connector end that is not glued.
fn free(x: f64, y: f64) -> End {
    End {
        x,
        y,
        ..End::default()
    }
}

#[test]
fn connector_golden() {
    let (shape, connects) = connector_xml(3, glued(3.0, 9.5, 1, 2), glued(5.0, 9.5, 2, 4)).unwrap();
    assert_eq!(
        String::from_utf8(shape).unwrap(),
        golden("emit/connector.xml")
    );
    let got: Vec<String> = connects
        .into_iter()
        .map(|c| String::from_utf8(c).unwrap())
        .collect();
    assert_eq!(got.join("\n"), golden("emit/connects.txt"));
}

#[test]
fn connector_free_begin() {
    let (shape, connects) = connector_xml(3, free(3.0, 9.5), glued(5.0, 9.5, 2, 4)).unwrap();
    let shape = String::from_utf8(shape).unwrap();
    assert!(
        shape.contains("<Cell N='BeginX' V='3'/><Cell N='BeginY' V='9.5'/>"),
        "{shape}"
    );
    let want = "<Connect FromSheet='3' FromCell='EndX' FromPart='12' ToSheet='2' ToCell='Connections.X4' ToPart='103'/>";
    assert_eq!(connects, [want.as_bytes()]);
}

#[test]
fn connector_refusals() {
    for (begin, end) in [
        (free(3.0, 9.5), free(3.0, 9.5)),
        (glued(3.0, 9.5, 1, 0), free(5.0, 9.5)),
        (glued(3.0, 9.5, 1, -1), free(5.0, 9.5)),
        (glued(3.0, 9.5, 0, 2), free(5.0, 9.5)),
        (free(f64::NAN, 9.5), free(5.0, 9.5)),
        (free(3.0, 9.5), free(5.0, f64::INFINITY)),
    ] {
        assert!(connector_xml(3, begin, end).is_none(), "{begin:?} {end:?}");
    }
}

#[test]
fn shape_golden() {
    let r = Shape {
        pin_x: 2.0,
        pin_y: 9.5,
        loc_pin_x: 1.0,
        loc_pin_y: 0.5,
        ..rect()
    };
    assert_eq!(text(shape_xml(&r)), golden("emit/rect.xml"));
    let e = Shape {
        id: 2,
        geom: "ellipse".into(),
        pin_x: 6.0,
        ..r
    };
    assert_eq!(text(shape_xml(&e)), golden("emit/ellipse.xml"));
}

#[test]
fn shape_cells() {
    let rows = [
        (
            Shape {
                name: "A&B".into(),
                ..rect()
            },
            "<Shape ID='1' NameU='A&amp;B' Name='A&amp;B'",
        ),
        (
            Shape {
                fill_hex: "#FF0000".into(),
                ..rect()
            },
            "<Cell N='FlipY' V='0'/><Cell N='FillForegnd' V='#FF0000'/><Cell N='FillPattern' V='1'/>",
        ),
        (
            Shape {
                line_hex: "#00FF00".into(),
                line_weight: 0.025,
                ..rect()
            },
            "<Cell N='LineColor' V='#00FF00'/><Cell N='LineWeight' V='0.025'/>",
        ),
        (
            Shape {
                loc_pin_x: 0.5,
                loc_pin_y: 0.25,
                ..rect()
            },
            "<Cell N='LocPinX' V='0.5' F='Width*0.25'/><Cell N='LocPinY' V='0.25' F='Height*0.25'/>",
        ),
        (
            Shape {
                angle: 1.5,
                flip_x: true,
                flip_y: true,
                ..rect()
            },
            "<Cell N='Angle' V='1.5'/><Cell N='FlipX' V='1'/><Cell N='FlipY' V='1'/>",
        ),
    ];
    for (s, want) in rows {
        let got = text(shape_xml(&s));
        assert!(got.contains(want), "{got}: want {want}");
    }
    assert!(!text(shape_xml(&rect())).contains("LineWeight"));
}

#[test]
fn shape_paths() {
    let points = vec![
        geom::Pt { x: 0.0, y: 0.0 },
        geom::Pt { x: 1.0, y: 0.5 },
        geom::Pt { x: 0.0, y: 1.0 },
    ];
    let got = text(shape_xml(&Shape {
        geom: "polyline".into(),
        points: points.clone(),
        closed: true,
        ..rect()
    }));
    let want = "<Section N='Geometry' IX='0'><Cell N='NoFill' V='0'/><Cell N='NoLine' V='0'/><Cell N='NoShow' V='0'/><Cell N='NoSnap' V='0'/><Cell N='NoQuickDrag' V='0'/><Row T='RelMoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='RelLineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0.5'/></Row><Row T='RelLineTo' IX='3'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row><Row T='RelLineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row></Section></Shape>";
    assert!(got.ends_with(want), "{got}");
    let short = Shape {
        geom: "polyline".into(),
        points: points[..1].to_vec(),
        ..rect()
    };
    let err = shape_xml(&short).unwrap_err().to_string();
    assert_eq!(
        err,
        "vsdx: emit ShapeXML: a path needs at least 2 points, got 1"
    );
}

#[test]
fn shape_refusals() {
    let (nan, inf) = (f64::NAN, f64::INFINITY);
    let rows = [
        (
            Shape {
                geom: "triangle".into(),
                ..rect()
            },
            "unknown geom \"triangle\" (want rect, ellipse, polyline or curve)",
        ),
        (
            Shape {
                width: 0.0,
                ..rect()
            },
            "Width must be positive, got 0",
        ),
        (
            Shape {
                height: 0.0,
                ..rect()
            },
            "Height must be positive, got 0",
        ),
        (
            Shape {
                width: inf,
                ..rect()
            },
            "Width +Inf is not finite",
        ),
        (
            Shape {
                height: nan,
                ..rect()
            },
            "Height NaN is not finite",
        ),
        (
            Shape {
                pin_x: nan,
                ..rect()
            },
            "PinX NaN is not finite",
        ),
        (
            Shape {
                pin_y: inf,
                ..rect()
            },
            "PinY +Inf is not finite",
        ),
        (
            Shape {
                angle: -inf,
                ..rect()
            },
            "Angle -Inf is not finite",
        ),
        (
            Shape {
                loc_pin_x: -inf,
                ..rect()
            },
            "LocPinX -Inf is not finite",
        ),
        (
            Shape {
                loc_pin_y: nan,
                ..rect()
            },
            "LocPinY NaN is not finite",
        ),
        (
            Shape {
                line_weight: nan,
                ..rect()
            },
            "LineWeight NaN is not finite",
        ),
        (
            Shape {
                line_weight: -0.01,
                ..rect()
            },
            "LineWeight -0.01 is negative",
        ),
    ];
    for (s, want) in rows {
        assert_eq!(
            shape_xml(&s).unwrap_err().to_string(),
            format!("vsdx: emit ShapeXML: {want}")
        );
    }
}

/// page is a page of the given name, size and orientation.
fn page(name: &str, width: f64, height: f64, orientation: i64) -> Page {
    Page {
        id: 1,
        name: name.into(),
        width,
        height,
        orientation,
        rel_id: "rId1".into(),
    }
}

#[test]
fn page_golden() {
    let wide = Page {
        rel_id: "rId2".into(),
        ..page("Wide", 17.0, 11.0, 2)
    };
    assert_eq!(text(page_xml(&wide)), golden("emit/page-wide.xml"));
    let pages = golden("blank/visio/pages/pages.xml");
    let (start, end) = (
        pages.find("<Page ").unwrap(),
        pages.find("</Page>").unwrap(),
    );
    let blank = Page {
        id: 0,
        ..page("Page-1", 8.5, 11.0, 0)
    };
    assert_eq!(
        text(page_xml(&blank)) + "\n",
        pages[start..end].to_string() + "</Page>\n"
    );
    let named = text(page_xml(&page("A&B's", 8.5, 11.0, 0)));
    assert!(
        named.contains("NameU='A&amp;B&apos;s' Name='A&amp;B&apos;s'"),
        "{named}"
    );
    assert_eq!(
        text(Ok(page_contents_xml())),
        golden("blank/visio/pages/page1.xml")
    );
}

#[test]
fn page_refusals() {
    let rows = [
        (
            page("X", 8.5, 11.0, 3),
            "print orientation 3 is not 0 (none), 1 (portrait) or 2 (landscape)",
        ),
        (
            page("X", 8.5, 11.0, -1),
            "print orientation -1 is not 0 (none), 1 (portrait) or 2 (landscape)",
        ),
        (
            page("X", f64::NAN, 11.0, 0),
            "page size (NaN, 11) inches is not finite",
        ),
        (
            page("X", 8.5, f64::INFINITY, 0),
            "page size (8.5, +Inf) inches is not finite",
        ),
        (
            page("X", 0.0, 11.0, 0),
            "page size (0, 11) inches must be positive",
        ),
        (
            page("X", 8.5, -8.5, 0),
            "page size (8.5, -8.5) inches must be positive",
        ),
    ];
    for (p, want) in rows {
        assert_eq!(
            page_xml(&p).unwrap_err().to_string(),
            format!("vsdx emit: {want}")
        );
    }
}

/// parse_html's result written by text_xml.
#[test]
fn text_xml_of_html() {
    let rows = [
        // plain
        ("<p>Start</p>", "", "<Text>Start\n</Text>"),
        // bold
        (
            "<p><b>End</b></p>",
            "<Section N='Character'><Row IX='0'><Cell N='Style' V='1'/></Row></Section>",
            "<Text><cp IX='0'/>End\n</Text>",
        ),
        // paragraph align
        (
            r##"<p>A</p><p style="text-align:center">B</p>"##,
            "<Section N='Paragraph'><Row IX='0'/><Row IX='1'><Cell N='HorzAlign' V='1'/></Row></Section>",
            "<Text><pp IX='0'/>A\n<pp IX='1'/>B\n</Text>",
        ),
        // break
        ("<p>a<br/>b</p>", "", "<Text>a\u{2028}b\n</Text>"),
        // size 12pt
        (
            r##"<p><span style="font-size:12pt">x</span></p>"##,
            "<Section N='Character'><Row IX='0'><Cell N='Size' V='0.16666666666666666'/></Row></Section>",
            "<Text><cp IX='0'/>x\n</Text>",
        ),
        // size 10pt
        (
            r##"<p><span style="font-size:10pt">x</span></p>"##,
            "<Section N='Character'><Row IX='0'><Cell N='Size' V='0.1388888888888889'/></Row></Section>",
            "<Text><cp IX='0'/>x\n</Text>",
        ),
        // size 10.5pt
        (
            r##"<p><span style="font-size:10.5pt">x</span></p>"##,
            "<Section N='Character'><Row IX='0'><Cell N='Size' V='0.14583333333333334'/></Row></Section>",
            "<Text><cp IX='0'/>x\n</Text>",
        ),
        // escaped
        ("<p>a&lt;b</p>", "", "<Text>a&lt;b\n</Text>"),
        // mixed runs
        (
            "<p><b>A</b> b</p>",
            "<Section N='Character'><Row IX='0'/><Row IX='1'><Cell N='Style' V='1'/></Row></Section>",
            "<Text><cp IX='1'/>A<cp IX='0'/> b\n</Text>",
        ),
        // full character
        (
            r##"<p><i><u><s><span style="font-size:10pt;color:#00FF00;font-family:'Arial'">x</span></s></u></i></p>"##,
            "<Section N='Character'><Row IX='0'><Cell N='Style' V='6'/><Cell N='Size' V='0.1388888888888889'/><Cell N='Color' V='#00FF00'/><Cell N='Font' V='Arial'/><Cell N='Strikethru' V='1'/></Row></Section>",
            "<Text><cp IX='0'/>x\n</Text>",
        ),
        // bold off
        (
            r##"<p><span style="font-weight:normal">x</span></p>"##,
            "<Section N='Character'><Row IX='0'><Cell N='Style' V='0'/></Row></Section>",
            "<Text><cp IX='0'/>x\n</Text>",
        ),
        // bullet
        (
            "<p>A</p><ul><li>B</li></ul>",
            "<Section N='Paragraph'><Row IX='0'/><Row IX='1'><Cell N='Bullet' V='1'/></Row></Section>",
            "<Text><pp IX='0'/>A\n<pp IX='1'/>B\n</Text>",
        ),
        // bullet char
        (
            r##"<p>A</p><ul><li data-char="•">B</li></ul>"##,
            "<Section N='Paragraph'><Row IX='0'/><Row IX='1'><Cell N='Bullet' V='1'/><Cell N='BulletStr' V='•'/></Row></Section>",
            "<Text><pp IX='0'/>A\n<pp IX='1'/>B\n</Text>",
        ),
        // full paragraph
        (
            r##"<p style="text-align:right;margin-left:18pt;margin-right:9pt;text-indent:-18pt;margin-top:6pt;margin-bottom:3pt;line-height:120%">x</p>"##,
            "<Section N='Paragraph'><Row IX='0'><Cell N='HorzAlign' V='2'/><Cell N='IndLeft' V='0.25'/><Cell N='IndRight' V='0.125'/><Cell N='IndFirst' V='-0.25'/><Cell N='SpBefore' V='0.08333333333333333'/><Cell N='SpAfter' V='0.041666666666666664'/><Cell N='SpLine' V='-1.2'/></Row></Section>",
            "<Text><pp IX='0'/>x\n</Text>",
        ),
        // line height points
        (
            r##"<p style="line-height:14pt">x</p>"##,
            "<Section N='Paragraph'><Row IX='0'><Cell N='SpLine' V='0.19444444444444445'/></Row></Section>",
            "<Text><pp IX='0'/>x\n</Text>",
        ),
        // empty
        ("", "", "<Text></Text>"),
    ];
    for (html, want_sections, want_text) in rows {
        let (b, f) = vsdx_text::parse_html(html).unwrap();
        let (sections, text_el) = text_xml(&b, &f).unwrap();
        assert_eq!(text(Ok(sections)), want_sections, "{html}");
        assert_eq!(text(Ok(text_el)), want_text, "{html}");
    }
}

/// one is a body of one run.
fn one(run: Run) -> Body {
    Body {
        paras: vec![Para {
            pp: -1,
            runs: vec![run],
        }],
        terminated: false,
    }
}

/// char0 and para0 are the formats of row 0.
fn char0(f: CharFormat) -> Formats {
    Formats {
        char: [(0, f)].into(),
        ..Formats::default()
    }
}

/// para0 is the format of Paragraph row 0.
fn para0(f: ParaFormat) -> Formats {
    Formats {
        para: [(0, f)].into(),
        ..Formats::default()
    }
}

/// Row -1 is row 0 by default, as Visio reads it: no marker is written.
#[test]
fn text_xml_direct() {
    let b = one(Run {
        cp: -1,
        text: "x".into(),
        field: -1,
        ..Run::default()
    });
    let (sections, text_el) = text_xml(
        &b,
        &char0(CharFormat {
            bold: "on".into(),
            ..CharFormat::default()
        }),
    )
    .unwrap();
    assert_eq!(
        text(Ok(sections)),
        "<Section N='Character'><Row IX='0'><Cell N='Style' V='1'/></Row></Section>"
    );
    assert_eq!(text(Ok(text_el)), "<Text>x</Text>");
}

#[test]
fn text_xml_refusals() {
    let c = CharFormat::default;
    let p = ParaFormat::default;
    let none = Body::default;
    let rows = [
        (
            none(),
            char0(CharFormat {
                size: "wide".into(),
                ..c()
            }),
            "row 0 cell Size: \"wide\" is not a point length",
        ),
        (
            none(),
            char0(CharFormat {
                color: "red".into(),
                ..c()
            }),
            "character row 0: color \"red\" is not #RRGGBB",
        ),
        (
            none(),
            char0(CharFormat {
                bold: "yes".into(),
                ..c()
            }),
            "character row 0: style value \"yes\" is not on, off or empty",
        ),
        (
            none(),
            para0(ParaFormat {
                align: "middle".into(),
                ..p()
            }),
            "paragraph row 0: align \"middle\" is not left, center, right, justify or empty",
        ),
        (
            none(),
            para0(ParaFormat {
                line_height: "wide".into(),
                ..p()
            }),
            "row 0 cell SpLine: \"wide\" is not a point length",
        ),
        (
            none(),
            para0(ParaFormat {
                line_height: "x%".into(),
                ..p()
            }),
            "row 0 cell SpLine: \"x%\" is not a percentage or points",
        ),
        (
            none(),
            para0(ParaFormat {
                margin_left: "wide".into(),
                ..p()
            }),
            "row 0 cell IndLeft: \"wide\" is not a point length",
        ),
        (
            Body {
                paras: vec![Para {
                    pp: -2,
                    runs: vec![],
                }],
                terminated: false,
            },
            Formats::default(),
            "paragraph 0 pp -2 is below -1",
        ),
        (
            one(Run {
                cp: -2,
                field: -1,
                ..Run::default()
            }),
            Formats::default(),
            "paragraph 0 run 0 cp -2 is below -1",
        ),
        (
            one(Run {
                cp: -1,
                field: -1,
                ref_: "page0/s5/field:1".into(),
                ..Run::default()
            }),
            Formats::default(),
            "paragraph 0 run 0: field page0/s5/field:1 is not resolved to a Field row (the writing op maps it first)",
        ),
        (
            none(),
            Formats {
                char: [(-1, c())].into(),
                ..Formats::default()
            },
            "character row -1 is negative",
        ),
    ];
    for (b, f, want) in rows {
        assert_eq!(
            text_xml(&b, &f).unwrap_err().to_string(),
            format!("vsdx emit: TextXML: {want}")
        );
    }
}

#[test]
fn text_xml_fields() {
    let mut b = one(Run {
        cp: -1,
        text: "3".into(),
        field: 2,
        ref_: "page0/s5/field:1".into(),
        ..Run::default()
    });
    b.terminated = true;
    let (_, text_el) = text_xml(&b, &Formats::default()).unwrap();
    assert_eq!(text(Ok(text_el)), "<Text><fld IX='2'>3</fld>\n</Text>");
}

/// Every row holds the same cells: the format's own, base's marked
/// inherited, 0 for an absent flag, and none for a Themed value.
#[test]
fn canonical_rows() {
    let b = one(Run {
        cp: -1,
        text: "x".into(),
        field: -1,
        ..Run::default()
    });
    let f = Formats {
        char: [(
            0,
            CharFormat {
                italic: "on".into(),
                bold: "off".into(),
                size: stored("0.5"),
                ..CharFormat::default()
            },
        )]
        .into(),
        para: [(
            0,
            ParaFormat {
                bullet_off: true,
                line_height: "120%".into(),
                ..ParaFormat::default()
            },
        )]
        .into(),
    };
    let base: Base = Rc::new(|_, _, cell| match cell {
        "Style" => Some("5".into()),
        "Font" => Some("Themed".into()),
        "Color" => Some("a'b".into()),
        "IndLeft" => Some("0.25".into()),
        _ => None,
    });
    let (sections, text_el) = canonical_text_xml(&b, &f, Some(&base)).unwrap();
    let want = "<Section N='Character'><Row IX='0'><Cell N='Color' V='a&apos;b' F='Inh'/><Cell N='Style' V='6'/><Cell N='Size' V='0.5'/><Cell N='Strikethru' V='0' F='Inh'/></Row></Section><Section N='Paragraph'><Row IX='0'><Cell N='IndLeft' V='0.25' F='Inh'/><Cell N='SpLine' V='-1.2'/><Cell N='Bullet' V='0'/></Row></Section>";
    assert_eq!(text(Ok(sections)), want);
    assert_eq!(text(Ok(text_el)), "<Text><pp IX='0'/><cp IX='0'/>x</Text>");
}
