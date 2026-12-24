use crate::*;
use geom::{GeomBox, Pt};
use gostd::json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use vsdx_inherit::{Resolver, Shape};
use vsdx_sheet::{Key, SheetCell, indexed_row_cell, named_row_cell, shape_cell};
use vsdx_text::{CharFormat, Formats, ParaFormat};

/// strings returns the owned strings of v.
fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// parse returns the root of src.
fn parse(src: &'static str) -> ooxml_tree::Node {
    ooxml_tree::parse_string(src).unwrap().root().unwrap()
}

/// shape_of returns the shape of one Shape element.
fn shape_of(src: &'static str) -> Rc<Shape> {
    read_shape_head(parse(src), 0, false).s
}

/// omission is an Omission of prop.
fn omission(prop: &str, reason: &str) -> Omission {
    Omission {
        prop: prop.into(),
        reason: reason.into(),
    }
}

#[test]
fn cell_key_forms() {
    let no_fill = Key {
        section: "Geometry".into(),
        section_ix: 0,
        row_ix: -1,
        cell: "NoFill".into(),
        ..Key::default()
    };
    for (key, want) in [
        (shape_cell("PinX"), "PinX"),
        (
            named_row_cell("Property", "Cost", "Value"),
            "Prop.Cost.Value",
        ),
        (named_row_cell("Control", "Row_1", "X"), "Controls.Row_1.X"),
        (
            named_row_cell("User", "visVersion", "Value"),
            "User.visVersion.Value",
        ),
        (indexed_row_cell("Geometry", 0, 2, "X"), "Geometry1.X2"),
        (no_fill, "Geometry1.NoFill"),
        (indexed_row_cell("Connection", -1, 0, "X"), "Connections.X1"),
        (indexed_row_cell("Character", -1, 1, "Size"), "Char.Size[2]"),
        (
            indexed_row_cell("Paragraph", -1, 0, "HorzAlign"),
            "Para.HorzAlign[1]",
        ),
        (indexed_row_cell("Layer", -1, 0, "Name"), "Layer[1].Name"),
        (
            named_row_cell("Hyperlink", "Row_1", "Address"),
            "Hyperlink.Row_1.Address",
        ),
        (
            named_row_cell("Actions", "Row_1", "Menu"),
            "Actions.Row_1.Menu",
        ),
        (
            indexed_row_cell("Tabs", -1, 0, "Position"),
            "Tabs.Position[1]",
        ),
        (indexed_row_cell("Field", -1, 0, "Value"), "Fields.Value[1]"),
        (indexed_row_cell("Geometry", 1, 1, "Y"), "Geometry2.Y1"),
        (indexed_row_cell("Connection", -1, 2, "Y"), "Connections.Y3"),
        (indexed_row_cell("Scratch", -1, 0, "X"), "Scratch.X1"),
    ] {
        assert_eq!(cell_key(&key), want);
    }
}

#[test]
fn box_origin_is_the_most_inherited() {
    for (origins, want) in [
        (&["local", "master"][..], "master"),
        (&["local", "inherited"], "inherited"),
        (&["style", "master"], "style"),
        (&[], ""),
        (&["local"], "local"),
        (&["inherited", "master"], "master"),
        (&["local", "inherited", "master", "style"], "style"),
        (&["", "local"], "local"),
    ] {
        assert_eq!(box_origin(origins), want, "{origins:?}");
    }
}

#[test]
fn raw_cells_keep_stored_order() {
    let s = shape_of(
        "<Shape ID='1'><Cell N='PinX' V='2'/><Cell N='PinX' V='9'/>\
         <Section N='Character'><Row IX='0'><Cell N='Style' V='1'/></Row></Section>\
         <Section N='Property'><Row N='Cost'><Cell N='Value' V='12.5' U='CY'/></Row></Section>\
         <Section N='Geometry' IX='0'><Cell N='NoFill' V='0'/><Row IX='1'><Cell N='X' V='0'/></Row></Section>\
         <Section><Row IX='0'><Cell N='X' V='1'/></Row></Section>\
         <Section N='Character'><Row><Cell N='Size' V='9'/></Row></Section></Shape>",
    );
    let got = raw_cells(s.sheet.borrow().as_deref());
    let got: Vec<_> = got
        .iter()
        .map(|c| (c.key.as_str(), c.v.as_str(), c.u.as_str()))
        .collect();
    let want = [
        ("PinX", "2", ""),
        ("Char.Style[1]", "1", ""),
        ("Prop.Cost.Value", "12.5", "CY"),
        ("Geometry1.NoFill", "0", ""),
        ("Geometry1.X1", "0", ""),
    ];
    assert_eq!(got, want);
    assert!(raw_cells(None).is_empty());
}

#[test]
fn connect_notes_rows() {
    let connects = parse(
        "<Connects><Connect FromSheet='0' FromCell='BeginX' ToSheet='7' ToCell='PinX'/>\
         <Connect FromSheet='9' FromCell='EndX' ToSheet='7' ToCell='PinX'/>\
         <Connect FromSheet='99' FromCell='Controls.Row_1' ToSheet='7' ToCell='PinX'/>\
         <Connect FromSheet='x' FromCell='EndX' ToSheet='7' ToCell='PinX'/>\
         <Connect FromSheet='99' ToSheet='7' ToCell='PinX'/>\
         <Other FromSheet='99' FromCell='EndX'/></Connects>",
    );
    let p = Page::default();
    connect_notes(&p, connects, |id| id == 9);
    assert_eq!(p.notes.borrow().len(), 3);
}

/// style_resolver returns a resolver whose only style sheet is 9.
fn style_resolver() -> Rc<Resolver> {
    let node = parse(
        "<StyleSheet ID='9'><Section N='Character'><Row IX='0'><Cell N='Style' V='1'/>\
         <Cell N='Size' V='0.1666666666666667'/><Cell N='Color' V='0'/><Cell N='Font' V='Calibri'/>\
         <Cell N='Strikethru' V='0'/></Row></Section><Section N='Paragraph'><Row IX='0'>\
         <Cell N='HorzAlign' V='1'/><Cell N='Bullet' V='0'/><Cell N='BulletStr' V=''/>\
         <Cell N='IndLeft' V='0'/><Cell N='IndRight' V='0'/><Cell N='IndFirst' V='0'/>\
         <Cell N='SpBefore' V='0'/><Cell N='SpAfter' V='0'/></Row></Section></StyleSheet>",
    );
    let style = vsdx_doc::StyleSheet {
        id: 9,
        name: String::new(),
        name_u: String::new(),
        line_style: 0,
        fill_style: 0,
        text_style: 0,
        has_line: false,
        has_fill: false,
        has_text: false,
        node,
    };
    let d = vsdx_doc::Document::default();
    d.styles.borrow_mut().insert(9, Rc::new(style));
    vsdx_inherit::new(&Rc::new(d))
}

#[test]
fn formats_over_a_style() {
    let r = style_resolver();
    let char = |cells: &str, want: CharFormat| {
        let src = format!(
            "<Shape ID='1' TextStyle='9'><Section N='Character'><Row IX='0'>{cells}</Row></Section></Shape>"
        );
        let mut got = Formats::default();
        formats_into(&r, &shape_of(src.leak()), &mut got);
        assert_eq!(got.char.get(&0), Some(&want), "{cells}");
        assert!(got.para.is_empty());
    };
    let para = |cells: &str, want: ParaFormat| {
        let src = format!(
            "<Shape ID='1' TextStyle='9'><Section N='Paragraph'><Row IX='0'>{cells}</Row></Section></Shape>"
        );
        let mut got = Formats::default();
        formats_into(&r, &shape_of(src.leak()), &mut got);
        assert_eq!(got.para.get(&0), Some(&want), "{cells}");
        assert!(got.char.is_empty());
    };
    let c = CharFormat::default;
    let p = ParaFormat::default;
    char(
        "<Cell N='Style' V='0'/>",
        CharFormat {
            bold: "off".into(),
            ..c()
        },
    );
    let bits = CharFormat {
        bold: "off".into(),
        italic: "on".into(),
        underline: "on".into(),
        ..c()
    };
    char("<Cell N='Style' V='6'/>", bits);
    char(
        "<Cell N='Strikethru' V='1'/>",
        CharFormat {
            strike: "on".into(),
            ..c()
        },
    );
    char("<Cell N='Strikethru' V='0'/>", c());
    char("<Cell N='Size' V='0.1666666666666667'/>", c());
    char(
        "<Cell N='Size' V='0.1388888888888889'/>",
        CharFormat {
            size: "10".into(),
            ..c()
        },
    );
    char("<Cell N='Size' V='0.1388888888888889' F='Inh'/>", c());
    char("<Cell N='Style' V='6' F='Inh'/>", c());
    char(
        "<Cell N='Color' V='2'/>",
        CharFormat {
            color: "#FF0000".into(),
            ..c()
        },
    );
    char("<Cell N='Font' V='Themed'/>", c());
    char(
        "<Cell N='Font' V='Arial'/>",
        CharFormat {
            font: "Arial".into(),
            ..c()
        },
    );
    char("<Cell N='Font' V='A;B'/>", c());
    para("<Cell N='HorzAlign' V='0' F='Inh'/>", p());
    para(
        "<Cell N='HorzAlign' V='0'/>",
        ParaFormat {
            align: "left".into(),
            ..p()
        },
    );
    para("<Cell N='HorzAlign' V='4'/>", p());
    let bullet = ParaFormat {
        bullet: true,
        bullet_char: "•".into(),
        ..p()
    };
    para(
        "<Cell N='Bullet' V='1'/><Cell N='BulletStr' V='•'/>",
        bullet,
    );
    para(
        "<Cell N='IndLeft' V='0.25'/>",
        ParaFormat {
            margin_left: "18pt".into(),
            ..p()
        },
    );
    para(
        "<Cell N='IndRight' V='0.125'/>",
        ParaFormat {
            margin_right: "9pt".into(),
            ..p()
        },
    );
    para(
        "<Cell N='IndFirst' V='-0.25'/>",
        ParaFormat {
            indent: "-18pt".into(),
            ..p()
        },
    );
    para(
        "<Cell N='SpBefore' V='0.0833333333333333'/>",
        ParaFormat {
            space_before: "6pt".into(),
            ..p()
        },
    );
    para(
        "<Cell N='SpAfter' V='0.0833333333333333'/>",
        ParaFormat {
            space_after: "6pt".into(),
            ..p()
        },
    );
    para(
        "<Cell N='SpLine' V='-1.2'/>",
        ParaFormat {
            line_height: "120%".into(),
            ..p()
        },
    );
    para(
        "<Cell N='SpLine' V='0.2'/>",
        ParaFormat {
            line_height: "14.4pt".into(),
            ..p()
        },
    );
}

/// letter is a page of 8.5 by 11 inches holding o.
fn letter(id: &str, o: Object) -> Page {
    Page {
        id: RefCell::new(id.into()),
        w: Cell::new(8.5),
        h: Cell::new(11.0),
        has_size: Cell::new(true),
        objects: RefCell::new(vec![Rc::new(o)]),
        ..Page::default()
    }
}

/// boxed is an object with a box.
fn boxed(x: f64, y: f64, w: f64, h: f64) -> Object {
    let b = GeomBox {
        x,
        y,
        w,
        h,
        ..GeomBox::default()
    };
    Object {
        id: "page0/s1".into(),
        box_: RefCell::new(Some(Rc::new(b))),
        ..Object::default()
    }
}

/// ends is a connector with a from end and, when some, a to end.
fn ends(from: (f64, f64), to: Option<(f64, f64)>) -> Object {
    let pt = |(x, y): (f64, f64)| Rc::new(Pt { x, y });
    Object {
        id: "page0/s1".into(),
        kind: CONNECTOR.into(),
        from: RefCell::new(Some(pt(from))),
        to: RefCell::new(to.map(pt)),
        ..Object::default()
    }
}

#[test]
fn off_page_objects() {
    let child = Object {
        parent: "page0/s1".into(),
        ..boxed(108.0, -54.0, 72.0, 36.0)
    };
    let no_size = letter("page0", boxed(108.0, -54.0, 72.0, 36.0));
    no_size.has_size.set(false);
    for (name, page, want) in [
        (
            "wholly above",
            letter("page0", boxed(108.0, -54.0, 72.0, 36.0)),
            "[108,-54,72,36]",
        ),
        (
            "partly left",
            letter("page0", boxed(-36.0, 100.0, 72.0, 36.0)),
            "crosses",
        ),
        (
            "partly top",
            letter("page0", boxed(100.0, -18.0, 72.0, 36.0)),
            "crosses",
        ),
        (
            "partly right",
            letter("page0", boxed(580.0, 100.0, 72.0, 36.0)),
            "crosses",
        ),
        (
            "partly bottom",
            letter("page0", boxed(100.0, 770.0, 72.0, 36.0)),
            "crosses",
        ),
        (
            "wholly right",
            letter("page0", boxed(612.0, 100.0, 72.0, 36.0)),
            "[612,100,72,36]",
        ),
        (
            "along the edges",
            letter("page0", boxed(-0.001, 0.0, 612.002, 792.0)),
            "",
        ),
        ("group child", letter("page0", child), ""),
        (
            "master",
            letter("master2", boxed(108.0, -54.0, 72.0, 36.0)),
            "",
        ),
        ("no size", no_size, ""),
        ("no box or ends", letter("page0", Object::default()), ""),
        (
            "both above",
            letter("page0", ends((100.0, -100.0), Some((200.0, -20.0)))),
            "[100,-100,100,80]",
        ),
        (
            "one on page",
            letter("page0", ends((100.0, -100.0), Some((200.0, 100.0)))),
            "crosses",
        ),
        (
            "across",
            letter("page0", ends((-100.0, 100.0), Some((800.0, 100.0)))),
            "crosses",
        ),
        (
            "one end only",
            letter("page0", ends((100.0, -100.0), None)),
            "",
        ),
    ] {
        let edge = page.beyond_edge(&page.objects.borrow()[0]);
        let crosses = edge.is_some_and(|(reason, _)| reason == "crosses_edge");
        assert_eq!(crosses, want == "crosses", "{name}");
        off_page(&page);
        let got = page.hazards.take();
        if want.is_empty() || crosses {
            assert!(got.is_empty(), "{name}: {got:?}");
            continue;
        }
        let detail = format!("box {want} lies outside the page [0,0,612,792]");
        assert_eq!(
            got,
            [Hazard {
                kind: "off_page".into(),
                reason: "outside".into(),
                at: "page0/s1".into(),
                detail,
            }],
            "{name}"
        );
    }
}

#[test]
fn scale_text_units() {
    for (page, drawing, want, is_scaled) in [
        (("1", "IN"), ("120", "FT"), "1 in = 120 ft", true),
        (("1", "IN_F"), ("1", "IN_F"), "1 in = 1 in", false),
        (("1", "IN"), ("1", "IN_F"), "1 in = 1 in", false),
        (("2", "CM"), ("0.5", "M"), "2 cm = 0.5 m", true),
        (("1", "MM"), ("25.4", "MM"), "1 mm = 25.4 mm", true),
        (("", "IN"), ("1", "FT"), "", false),
    ] {
        let cell = |(v, u): (&'static str, &'static str)| SheetCell {
            v: v.into(),
            u: u.into(),
            ..SheetCell::default()
        };
        let (page, drawing) = (cell(page), cell(drawing));
        assert_eq!(scale_text(&page, &drawing), want);
        assert_eq!(scaled(&page, &drawing), is_scaled);
    }
}

#[test]
fn layer_members_note_a_missing_row() {
    let layer = |index, id: &str| Layer {
        index,
        id: id.into(),
        ..Layer::default()
    };
    let p = Page {
        id: RefCell::new("page0".into()),
        ..Page::default()
    };
    p.layers.replace(vec![
        layer(0, "page0/layer:Flowchart"),
        layer(1, "page0/layer:Connector"),
    ]);
    assert_eq!(
        layer_members(&p, "0;1"),
        strings(&["page0/layer:Flowchart", "page0/layer:Connector"])
    );
    assert!(layer_members(&p, "").is_empty());
    assert!(p.notes.borrow().is_empty());
    assert_eq!(
        layer_members(&p, "0;7"),
        strings(&["page0/layer:Flowchart"])
    );
    let notes = p.notes.take();
    assert_eq!(notes.len(), 1);
    assert_eq!(
        (notes[0].at.as_str(), notes[0].reason.as_str()),
        ("page0", "layer index 7 has no layer row")
    );
}

/// prop is a local Prop named name of page0/s9.
fn prop(name: &str, typ: &str, value: Value) -> Prop {
    Prop {
        id: format!("page0/s9/prop:{name}"),
        label: name.into(),
        type_: typ.into(),
        value,
        origin: vsdx_inherit::LOCAL,
        ..Prop::default()
    }
}

/// date is the value of a date row.
fn date(v: &str) -> Value {
    Value::Object([("date".to_string(), Value::String(v.into()))].into())
}

#[test]
fn props_of_every_type() {
    let s = shape_of(
        "<Shape ID='1'><Section N='Property'>\
         <Row N='Num'><Cell N='Value' V='abc'/><Cell N='Type' V='2'/></Row>\
         <Row N='Cur'><Cell N='Value' V='x'/><Cell N='Type' V='7'/></Row>\
         <Row N='Bool'><Cell N='Value' V='yes'/><Cell N='Type' V='3'/></Row>\
         <Row N='Off'><Cell N='Value' V='0'/><Cell N='Type' V='3'/></Row>\
         <Row N='NoDate'><Cell N='Value' V='' U='DATE'/><Cell N='Type' V='5'/></Row>\
         <Row N='NoVal'><Cell N='Type' V='2'/></Row>\
         <Row N='Odd'><Cell N='Value' V='z'/><Cell N='Type' V='9'/></Row>\
         <Row N='Fixed'><Cell N='Value' V='pick'/><Cell N='Type' V='1'/></Row>\
         <Row N='Dur'><Cell N='Value' V='PT1H'/><Cell N='Type' V='6'/></Row>\
         <Row N='Str'><Cell N='Value' V='' U='STR'/><Cell N='Type' V='0'/><Cell N='Invisible' V='x'/>\
         <Cell N='DataLinked' V='0'/><Cell N='Format' V='#,##0'/></Row>\
         <Row N='Bare'><Cell N='Value' V='plain'/></Row>\
         <Row N='When'><Cell N='Value' V='2024-01-02T03:04:05' U='DATE'/><Cell N='Type' V='5'/></Row>\
         <Row N='Len'><Cell N='Value' V='3.5' U='MM'/><Cell N='Type' V='2'/></Row>\
         <Row N='Money'><Cell N='Value' V='4.25' U='CY'/><Cell N='Type' V='7'/></Row>\
         </Section></Shape>",
    );
    let (props, omitted) = read_props("page0/s9", &Resolver::default(), &s);
    let text = |v: &str| Value::String(v.into());
    let want = [
        prop("Num", "number", text("abc")),
        prop("Cur", "currency", text("x")),
        prop("Bool", "boolean", text("yes")),
        prop("Off", "boolean", Value::Bool(false)),
        prop("NoDate", "date", Value::Null),
        prop("NoVal", "number", text("")),
        prop("Odd", "string", text("z")),
        prop("Fixed", "fixed_list", text("pick")),
        prop("Dur", "duration", text("PT1H")),
        Prop {
            format: "#,##0".into(),
            ..prop("Str", "string", text(""))
        },
        prop("Bare", "string", text("plain")),
        prop("When", "date", date("2024-01-02T03:04:05")),
        Prop {
            unit: "MM".into(),
            ..prop("Len", "number", Value::Float(3.5))
        },
        prop("Money", "currency", Value::Float(4.25)),
    ];
    assert_eq!(props, want);
    let want = [
        omission("page0/s9/prop:Num", r#"value "abc" is not a number"#),
        omission("page0/s9/prop:Cur", r#"value "x" is not a number"#),
        omission("page0/s9/prop:Bool", r#"value "yes" is not a boolean"#),
        omission("page0/s9/prop:NoDate", r#"date value "" is not a date"#),
        omission("page0/s9/prop:NoVal", r#"value "" is not a number"#),
        omission(
            "page0/s9/prop:Odd",
            r#"type "9" is not a known property type"#,
        ),
        omission(
            "page0/s9/prop:Str",
            r#"Invisible value "x" is not a boolean"#,
        ),
    ];
    assert_eq!(omitted, want);
}

#[test]
fn prop_dates() {
    for (v, want) in [
        ("2024-03-01T00:00:00", true),
        ("2024-02-30T00:00:00", false),
        ("2024-03-01T24:00:00", false),
        ("2024-03-01 00:00:00", false),
        ("0", false),
        ("45292", false),
        ("", false),
        ("2024-03-01T00:00:é", false),
    ] {
        assert_eq!(valid_prop_date(v), want, "{v}");
    }
}

/// painted runs paint on a new object for one shape.
fn painted(src: &'static str) -> Object {
    let o = Object::default();
    paint(&o, &Resolver::default(), &shape_of(src));
    o
}

#[test]
fn paint_of_local_cells() {
    let o = painted("<Shape ID='1'/>");
    assert!(
        o.fill.borrow().is_none() && o.line.borrow().is_none() && o.omitted.borrow().is_empty()
    );

    let o =
        painted("<Shape ID='1'><Cell N='FillPattern' V='x'/><Cell N='LinePattern' V='0'/></Shape>");
    assert!(o.fill.borrow().is_none());
    assert!(o.line.borrow().as_deref().is_some_and(|l| l.none));
    assert_eq!(
        *o.omitted.borrow(),
        [omission("fill", "FillPattern not a number")]
    );

    let o = painted(
        "<Shape ID='1'><Cell N='FillPattern' V='30'/><Cell N='FillForegnd' V='#102030'/>\
         <Cell N='LineWeight' V='0.020833333333333336'/><Cell N='LineColor' V='255'/></Shape>",
    );
    let fill = o.fill.borrow().clone().unwrap();
    assert!(fill.unshown.get() && fill.hex == "#102030");
    let line = o.line.borrow().clone().unwrap();
    assert!(line.has_w && (line.w - 1.5).abs() < 1e-9 && line.color.is_empty());
    let want = [
        omission("fill", "gradient fill not derived"),
        omission("line", "colour 255 not resolved"),
    ];
    assert_eq!(*o.omitted.borrow(), want);
}

#[test]
fn fill_patterns_not_shown() {
    assert_eq!(fill_unshown(1.0, "1"), "");
    assert_eq!(fill_unshown(24.0, "24"), "");
    assert_eq!(fill_unshown(25.0, "25"), "gradient fill not derived");
    assert_eq!(fill_unshown(40.0, "40"), "gradient fill not derived");
    for (n, v) in [(41.0, "41"), (1.5, "1.5"), (-1.0, "-1"), (1e300, "1e300")] {
        assert_eq!(fill_unshown(n, v), format!("FillPattern {v} not derived"));
    }
}

#[test]
fn geometry_of_a_cell_that_is_no_number() {
    let s = shape_of("<Shape ID='1'><Cell N='PinX' V='Themed'/></Shape>");
    let r = Resolver::default();
    assert_eq!(transform_of(&r, &s).err(), Some("PinX"));
    let o = Object {
        kind: SHAPE.into(),
        ..Object::default()
    };
    geometry(
        &o,
        &r,
        &s,
        &transform_of(&r, &s),
        vsdx_place::page(),
        11.0,
        &Options::default(),
    );
    assert!(o.box_.borrow().is_none());
    assert_eq!(*o.omitted.borrow(), [omission("box", "PinX not a number")]);
}

#[test]
fn site_numbers() {
    for (cell, want) in [
        ("Connections.X1", Some(1)),
        ("Connections.X12", Some(12)),
        ("Connections.X0", None),
        ("Connections.X", None),
        ("Connections.X+1", None),
        ("Connections.X99999999999999999999", None),
        ("PinX", None),
    ] {
        assert_eq!(site_number(cell), want, "{cell}");
    }
}

#[test]
fn missing_rows_are_noted_once() {
    let run = |cp| vsdx_text::Run {
        cp,
        ..vsdx_text::Run::default()
    };
    let para = |pp, runs| vsdx_text::Para { pp, runs };
    let body = vsdx_text::Body {
        paras: vec![
            para(3, vec![run(2), run(-1), run(2), run(0)]),
            para(3, vec![run(1)]),
        ],
        ..vsdx_text::Body::default()
    };
    let mut form = Formats::default();
    form.char.insert(0, CharFormat::default());
    let have = FormatRows {
        char: vec![1],
        para: Vec::new(),
    };
    let row = |name| {
        omission(
            "html",
            &format!("{name} the text names is not stored: its format is not shown"),
        )
    };
    assert_eq!(
        missing_row_notes(&body, &form, &have),
        [row("Paragraph row 3"), row("Character row 2")]
    );
}

#[test]
fn unreadable_objects_are_dropped() {
    let p = letter("page0", boxed(f64::INFINITY, 0.0, 1.0, 1.0));
    p.objects.borrow_mut().push(Rc::new(Object {
        id: "page0/s2".into(),
        ..Object::default()
    }));
    let conn = |connector: &str| Connection {
        connector: connector.into(),
        ..Connection::default()
    };
    p.connections
        .replace(vec![conn("page0/s1"), conn("page0/s2")]);
    drop_unreadable(&p);
    assert_eq!(p.objects.borrow().len(), 1);
    assert_eq!(*p.connections.borrow(), [conn("page0/s2")]);
    let notes = p.notes.borrow();
    assert_eq!(notes.len(), 1);
    assert_eq!(
        notes[0].reason,
        "the object is left out: its box is not a finite number in points"
    );
}

#[test]
fn crop_numbers() {
    for (v, want) in [
        (0.004, 0.0),
        (-0.004, 0.0),
        (1.005, 1.0),
        (12.345678, 12.35),
        (-12.345678, -12.35),
    ] {
        assert_eq!(round2(v), want, "{v}");
    }
    assert_eq!(round2(f64::NAN), i64::MIN as f64 / 100.0);
}

#[test]
fn header_px_needs_a_known_type() {
    let gif = b"GIF89a\x02\x00\x03\x00\x00\x00\x00";
    assert_eq!(header_px("image/gif", gif), None);
    assert_eq!(header_px(ooxml_ctypes::CT_IMAGE_PNG, b"no image"), None);
}

#[test]
fn head_writer_keeps_the_head() {
    let mut w = HeadWriter {
        max: 4,
        ..HeadWriter::default()
    };
    assert_eq!(w.write(b"abc").ok(), Some(3));
    assert_eq!(w.write(b"def").ok(), Some(3));
    assert_eq!(w.b, b"abcd");
}

#[test]
fn counter_clockwise_turns() {
    let turn = std::f64::consts::TAU;
    assert_eq!(ccw_turn(1.0, 1.5), 0.5);
    assert_eq!(ccw_turn(1.5, 1.0), -0.5 + turn);
    assert_eq!(ccw_turn(0.0, turn), 0.0);
}

#[test]
fn inner_declarations_win() {
    let outer = Decls::from([("xmlns", "a"), ("xmlns:r", "b")]);
    let merged = merge_decls(&outer, &Decls::from([("xmlns:r", "c"), ("xmlns:x", "d")]));
    assert_eq!(
        merged,
        Decls::from([("xmlns", "a"), ("xmlns:r", "c"), ("xmlns:x", "d")])
    );
}

/// A shape that uses a prefix its page declares is parsed as it stands: the
/// declaration, which can be as long as the page, is not copied for each
/// shape. A declaration that is none is the error it was.
#[test]
fn a_span_shares_the_page_declarations() {
    let span = "<Shape ID='1'><Rel r:id='rId1'/></Shape>";
    let decls = |raw| crate::visit::Decls::from([("xmlns:r", raw), ("xmlns:q", " xmlns:q=''")]);
    let raw = " xmlns:r = 'urn:rel'";
    let doc = crate::visit::parse_span(span, &decls(raw)).unwrap();
    assert_eq!(doc.node().raw_string(), span);
    let uri = doc.root().unwrap().lookup_prefix("r").unwrap();
    assert!(raw.as_bytes().as_ptr_range().contains(&uri.as_ptr()));
    for bad in [" xmlns:r=''", " xmlns:r='&no;'", " xmlns:r='<'", " xmlns:r"] {
        assert!(
            crate::visit::parse_span(span, &decls(bad)).is_err(),
            "{bad}"
        );
    }
}
