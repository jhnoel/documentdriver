//! Both views, the slide list and an encoder failure on a hand-made slide,
//! compared with what the Go program writes for the same values
//! (testdata/views.txt).
use geom::{GeomBox, Pt};
use pptx_derive::{
    Adjust, Handle, Media, Mod, PhRef, PicFill, ShownCustom, ShownPath, ShownRef, Site,
};
use pptx_model::{
    Arrow, Color, Conn, Fill, Geometry, Glue, Hazard, LayoutInfo, Line, MediaFacts, ModelCell,
    Notes, Object, Omission, PicProps, Placeholder, Prop, Slide, SlideInfo, Sum, Table, Text,
};
use pptx_view::{FULL, Options, SITES};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::rc::Rc;

/// Wraps a value as the model stores it.
fn some<T>(v: T) -> Option<Rc<T>> {
    Some(Rc::new(v))
}

/// The same behind a cell.
fn cell<T>(v: T) -> RefCell<Option<Rc<T>>> {
    RefCell::new(some(v))
}

fn map<V: From<String>>(pairs: &[(&str, &str)]) -> BTreeMap<String, V> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string().into()))
        .collect()
}

fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

fn color(kind: &str, val: &str, mods: &[(&str, &str)], hex: &str, alpha: f64) -> Color {
    let mods = mods
        .iter()
        .map(|(n, v)| Mod {
            name: n.to_string(),
            val: v.to_string(),
        })
        .collect();
    let comp = if kind == "hsl" { [1, 2, 3] } else { [0; 3] };
    Color {
        color: pptx_derive::Color {
            kind: kind.into(),
            val: val.into(),
            comp,
            mods,
            ..Default::default()
        },
        hex: hex.into(),
        alpha,
    }
}

fn fill(type_: &str, color: Option<Color>, xml: &str) -> Option<Rc<Fill>> {
    some(Fill {
        type_: type_.into(),
        color: color.map(Rc::new),
        xml: xml.into(),
    })
}

fn preset(name: &str) -> RefCell<Option<Rc<Geometry>>> {
    cell(Geometry {
        preset: name.into(),
        ..Default::default()
    })
}

fn path(d: &str, fill: &str, no_stroke: bool) -> ShownPath {
    ShownPath {
        d: d.into(),
        fill: fill.into(),
        no_stroke,
    }
}

fn adjust(name: &str, fmla: &str) -> Adjust {
    Adjust {
        name: name.into(),
        fmla: fmla.into(),
    }
}

fn guide(name: &str) -> ShownRef {
    ShownRef {
        name: name.into(),
        v: 0.0,
    }
}

fn lit(v: f64) -> ShownRef {
    ShownRef {
        name: String::new(),
        v,
    }
}

/// Adds an object of the given number, kind and box, completed by `f`.
fn add(
    s: &mut Slide,
    n: i64,
    kind: &str,
    b: Option<(f64, f64, f64, f64, f64, bool, bool)>,
    f: impl FnOnce(&mut Object),
) {
    let mut o = Object::default();
    o.id = format!("s{n}");
    o.raw_id = n.to_string();
    o.kind = kind.into();
    o.z = s.objects.borrow().len() as i64;
    o.m = geom::identity();
    o.box_ = b.map(|(x, y, w, h, rot, flip_h, flip_v)| {
        Rc::new(GeomBox {
            x,
            y,
            w,
            h,
            rot,
            flip_h,
            flip_v,
        })
    });
    o.stored = o.box_.clone();
    f(&mut o);
    s.objects.borrow_mut().push(Rc::new(o));
}

fn accent() -> Color {
    color(
        "scheme",
        "accent1",
        &[("lumMod", "75000"), ("inv", ""), ("tint", "50%")],
        "#2F5597",
        1.0,
    )
}

fn sample(font_scale: &str) -> Slide {
    let mut s = Slide {
        part: "/ppt/slides/slide1.xml".into(),
        name: "slide1".into(),
        w: 12192000.0,
        h: 6858000.0,
        ..Default::default()
    };
    s.colors = RefCell::new(map(&[
        ("dk1", "#000000"),
        ("accent1", "#4472C4"),
        ("a<b&", "#1"),
    ]));
    s.fonts = RefCell::new(map(&[("+mj-lt", "O'Neil & <Co>"), ("+mn-lt", "Calibri")]));
    s.hazards = RefCell::new(vec![Hazard {
        kind: "stale_connector".into(),
        at: "s5".into(),
        reason: "off_site".into(),
        detail: "start \"is\" <2> pt".into(),
    }]);
    s.omitted = RefCell::new(vec![Omission {
        prop: "theme".into(),
        reason: "none\u{2028}x".into(),
    }]);
    let s_ = &mut s;
    add(
        s_,
        2,
        "shape",
        Some((127000.0, 254000.0, 1270001.0, 635000.0, 30.0, true, false)),
        |o| {
            o.name = "A \"b\"\t\r\n<c>".into();
            o.descr = "d".into();
            o.title = "t".into();
            (o.tx_box, o.hidden) = (true, true);
            o.ph = some(Placeholder {
                type_: "title".into(),
                idx: String::new(),
            });
            o.geom = cell(Geometry {
                preset: "roundRect".into(),
                adj: vec![adjust("adj", "val 16667"), adjust("adj2", "*/ w 1 2")],
                ..Default::default()
            });
            o.fill = fill(
                "solid",
                Some(color("srgb", "FF0000", &[], "#FF0000", 0.5)),
                "",
            );
            o.line = some(Line {
                w: Some(12700.0),
                color: some(accent()),
                dash: "dash".into(),
                cap: "rnd".into(),
                head: some(Arrow {
                    type_: "triangle".into(),
                    w: "sm".into(),
                    len: String::new(),
                }),
                tail: some(Arrow {
                    type_: "none".into(),
                    ..Default::default()
                }),
                ..Default::default()
            });
            o.text = cell(Text {
                html: "<p>x &amp; y</p>".into(),
                plain: "x & y".into(),
                min_size: None,
                insets: [91440.0, 45720.0, 91440.0, 45720.0].map(Some),
                anchor: "ctr".into(),
                wrap: "square".into(),
                attrs: map(&[
                    ("anchor", "ctr"),
                    ("wrap", "square"),
                    ("lIns", "91440"),
                    ("tIns", "45720"),
                    ("rIns", "91440"),
                    ("bIns", "45720"),
                    ("vert", "horz"),
                    ("rot", "5400000"),
                    ("numCol", "2"),
                    ("spcCol", "127000"),
                    ("rtlCol", "true"),
                    ("upright", "maybe"),
                    ("forceAA", "0"),
                ]),
                autofit: pptx_derive::Autofit {
                    mode: "shrink".into(),
                    font_scale: font_scale.into(),
                    ln_spc_reduction: "10000".into(),
                    ..Default::default()
                },
                levels: vec![1],
            });
            o.sites = RefCell::new(vec![
                Site {
                    index: 0,
                    pt: pt(127000.0, 1.0),
                    ang: 0.0,
                },
                Site {
                    index: 1,
                    pt: pt(6350.0, 254000.0),
                    ang: 0.0,
                },
            ]);
            o.origin = RefCell::new(map(&[("box", "slide"), ("text.insets.lIns", "master")]));
            o.props = RefCell::new(vec![Prop {
                key: "text.lvl1.size".into(),
                value: "18".into(),
                origin: "presentation".into(),
            }]);
            o.omitted = RefCell::new(vec![Omission {
                prop: "geom".into(),
                reason: "why <not>".into(),
            }]);
        },
    );
    add(
        s_,
        3,
        "group",
        Some((0.0, 0.0, 2540000.0, 2540000.0, 45.0, true, true)),
        |o| {
            o.name = "G".into();
            o.fill = fill("gradFill", None, "<a:gradFill/>");
        },
    );
    add(
        s_,
        4,
        "picture",
        Some((0.0, 0.0, 1270000.0, 1270000.0, 90.0, false, true)),
        |o| {
            o.parent = "s3".into();
            o.image = RefCell::new("/ppt/media/i.png".into());
            o.geom = preset("rect");
            o.line = some(Line {
                none: true,
                ..Default::default()
            });
            let png = Media {
                has_px: true,
                w: 3,
                h: 4,
                ..Default::default()
            };
            o.pic = cell(PicProps {
                svg: "/ppt/media/i.svg".into(),
                media: some(MediaFacts {
                    type_: "image/png".into(),
                    media: Rc::new(png),
                    sum: Sum::Known("ab".into()),
                }),
                svg_media: some(MediaFacts {
                    type_: "image/svg+xml".into(),
                    media: Rc::default(),
                    sum: Sum::Known("cd".into()),
                }),
                fill: some(PicFill {
                    crop: Some([33333, -1, 8125, 0]),
                    fit: "stretch".into(),
                    fill_rect: Some([1000, 2000, 3000, 4000]),
                }),
                locks: vec!["noChangeAspect".into(), "noCrop".into()],
            });
        },
    );
    let to = pt(25400.0, 25400.0);
    add(
        s_,
        5,
        "connector",
        Some((0.0, 0.0, 25400.0, 25400.0, 10.0, false, true)),
        |o| {
            o.parent = "s3".into();
            o.conn = cell(Conn {
                to,
                curve: vec![
                    pt(0.0, 0.0),
                    pt(12700.0, 0.0),
                    pt(12700.0, 25400.0),
                    to,
                    pt(1.0, 2.0),
                    pt(3.0, 4.0),
                ],
                first: RefCell::new("h".into()),
                start: some(Glue {
                    raw_id: "2".into(),
                    id: RefCell::new("s2".into()),
                    site: 3,
                    ..Default::default()
                }),
                end: some(Glue {
                    raw_id: "17".into(),
                    site: 1,
                    ..Default::default()
                }),
                ..Default::default()
            });
            o.geom = preset("curvedConnector3");
            o.line = some(Line {
                color: some(color("hsl", "", &[], "", 1.0)),
                ..Default::default()
            });
        },
    );
    add(
        s_,
        6,
        "connector",
        Some((0.0, 0.0, 25400.0, 25400.0, 10.0, true, true)),
        |o| {
            o.conn = cell(Conn {
                to,
                elbows: vec![pt(12700.0, 0.0), pt(12700.0, 25400.0)],
                first: RefCell::new("v".into()),
                ..Default::default()
            });
            o.fill = fill("none", None, "");
            o.line = some(Line {
                fill_xml: "<a:gradFill rot=\"1\"/>".into(),
                ..Default::default()
            });
        },
    );
    add(
        s_,
        7,
        "connector",
        Some((0.0, 0.0, 25400.0, 25400.0, 10.0, true, true)),
        |o| {
            let end = some(Glue {
                raw_id: "9".into(),
                site: -2,
                ..Default::default()
            });
            o.conn = cell(Conn {
                first: RefCell::new("?".into()),
                end,
                ..Default::default()
            });
        },
    );
    add(
        s_,
        8,
        "shape",
        Some((0.0, 0.0, 12700.0, 0.0, 10.0, true, false)),
        |o| {
            o.conn = cell(Conn {
                to: pt(12700.0, 0.0),
                ..Default::default()
            });
            o.geom = preset("line");
            o.fill = fill("solid", None, "");
        },
    );
    let small = (12700.0, 12700.0, 25400.0, 38100.0, 0.0);
    let flipped = Some((small.0, small.1, small.2, small.3, small.4, true, true));
    add(s_, 9, "shape", flipped, |o| o.geom = preset("ellipse"));
    add(s_, 10, "shape", flipped, |o| {
        let parts = ShownCustom {
            has_av: true,
            has_gd: true,
            gd: vec![adjust("x1", "*/ w 1 2")],
            has_ah: true,
            ah: vec![Handle {
                kind: "ahXY".into(),
                attrs: vec![["gdRefX".into(), "adj".into()]],
                pos: ["x1".into(), "0".into()],
            }],
            has_cxn: true,
            cxn: vec![[lit(90.0), guide("hc"), lit(12700.0)]],
            rect: Some([guide("l"), lit(1.0), lit(12700.0), guide("b")]),
            ..Default::default()
        };
        o.geom = cell(Geometry {
            custom: true,
            path: "M 0 0 L 12700 6350 Z M 1 1".into(),
            paths: vec![
                path("M 0 0 L 12700 6350 Z", "none", false),
                path("M 1 1", "", true),
            ],
            parts: some(parts),
            ..Default::default()
        });
        o.fill = fill("solid", Some(accent()), "");
    });
    add(
        s_,
        11,
        "shape",
        Some((small.0, small.1, small.2, small.3, small.4, false, false)),
        |o| {
            let d = "M 0 0 L 12700 6350 Z";
            o.geom = cell(Geometry {
                custom: true,
                path: d.into(),
                paths: vec![path(d, "", false)],
                ..Default::default()
            });
        },
    );
    add(s_, 12, "shape", None, |o| {
        o.geom = cell(Geometry {
            custom: true,
            ..Default::default()
        });
        o.text = cell(Text {
            html: "<p></p>".into(),
            ..Default::default()
        });
    });
    let tc = |html: &str, has_text, col_span, row_span| ModelCell {
        merged: false,
        html: html.into(),
        has_text,
        col_span,
        row_span,
    };
    add(
        s_,
        13,
        "other",
        Some((12700.0, 25400.0, 38100.0, 25400.0, 0.0, false, false)),
        |o| {
            o.type_ = "table".into();
            let merged = ModelCell {
                merged: true,
                ..Default::default()
            };
            let cells = vec![
                vec![tc("<p>W</p>", true, 2, 1), merged],
                vec![tc("", false, 1, 1), tc("", true, 1, 5)],
            ];
            o.table = cell(Table {
                cols: Some(vec![12700.0, 25400.0]),
                rows: Some(vec![12700.0, 12700.0]),
                cells: Some(cells),
            });
        },
    );
    add(s_, 14, "other", None, |o| {
        o.type_ = "table".into();
        o.table = cell(Table {
            cols: Some(vec![]),
            rows: None,
            cells: Some(vec![]),
        });
    });
    s
}

#[test]
fn views_match_go() {
    let s = sample("62.5%");
    let opt = |detail: &str, units: &str| Options {
        detail: detail.into(),
        units: units.into(),
        ..Default::default()
    };
    let all = [
        opt("", ""),
        opt(SITES, ""),
        opt(FULL, ""),
        opt("", "emu"),
        opt(FULL, "emu"),
        Options {
            ids: vec!["slide1/s3".into(), "s9".into()],
            base: "sha256:ab".into(),
            ..Default::default()
        },
        Options {
            ids: vec!["s4".into()],
            ..Default::default()
        },
        Options {
            region: Some([0.0, 0.0, 5.0, 5.0]),
            ..Default::default()
        },
    ];
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    let mut out = String::new();
    for (i, o) in all.iter().enumerate() {
        let (j, v) = (
            pptx_view::json(&s, o).unwrap(),
            pptx_view::svg(&s, o).unwrap(),
        );
        write!(out, "== {i} <nil> <nil>\n{}{}", text(j), text(v)).unwrap();
    }
    // A font scale that is not a JSON number is left out.
    let left = |scale: &str| text(pptx_view::json(&sample(scale), &opt(FULL, "")).unwrap());
    assert!(!left("0x1p4%").contains("font_scale"));
    assert_eq!(left("0x1p4%"), left("x%"));

    let info = |index, name: &str, notes| SlideInfo {
        index,
        name: name.into(),
        notes,
        ..Default::default()
    };
    let mut first = info(
        1,
        "slide1",
        Notes {
            part: "n".into(),
            shown: true,
            html: "<p>n</p>".into(),
            ..Default::default()
        },
    );
    (first.part, first.title, first.objects) = ("/ppt/slides/slide1.xml".into(), "T".into(), 3);
    let mut second = info(2, "slide2", Notes::default());
    second.unreadable = true;
    let third = info(
        3,
        "slide3",
        Notes {
            part: "n".into(),
            reason: "r".into(),
            ..Default::default()
        },
    );
    let ph = |type_: &str, idx: &str| PhRef {
        type_: type_.into(),
        idx: idx.into(),
        ..Default::default()
    };
    let layouts = [
        LayoutInfo {
            part: "/ppt/slideLayouts/slideLayout2.xml".into(),
            has_name: true,
            has_type: true,
            type_: "title".into(),
            master: "m".into(),
            placeholders: vec![ph("title", ""), ph("", "1"), ph("", "")],
            ..Default::default()
        },
        LayoutInfo {
            part: "x".into(),
            ..Default::default()
        },
    ];
    let omitted = [Omission {
        prop: "/docProps/core.xml".into(),
        reason: "bad".into(),
    }];
    let props = map(&[("title", "x<y"), ("creator", "z")]);
    out += &text(
        pptx_view::slide_list(
            &[first, second, third],
            &layouts,
            &props,
            &omitted,
            "sha256:00",
        )
        .unwrap(),
    );
    out += &text(pptx_view::slide_list(&[], &[], &BTreeMap::new(), &[], "").unwrap());

    let want = include_str!("testdata/views.txt");
    for (i, (g, w)) in out.lines().zip(want.lines()).enumerate() {
        assert_eq!(g, w, "line {}", i + 1);
    }
    assert_eq!(out.len(), want.len());
}
