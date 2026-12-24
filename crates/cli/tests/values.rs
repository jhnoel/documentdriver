//! The value forms every format's plans share: colours, four-sided values,
//! enumerated values and lines.
use cli::*;

/// Decodes the JSON text with f, and gives what it returns with the faults
/// as "code path: message".
fn decoded<T>(text: &str, f: impl FnOnce(&mut Decoder, &Value) -> T) -> (T, Vec<String>) {
    let v = parse_json(text.as_bytes()).unwrap();
    let mut d = Decoder::new(text.as_bytes());
    let out = f(&mut d, &v);
    let faults = d.errs().iter();
    let faults = faults.map(|e| format!("{} {}: {}", e.code, e.path, e.message));
    (out, faults.collect())
}

/// Every form that can mean one colour is shown in one form.
#[test]
fn colours() {
    for text in [
        r##""#FF00AA""##,
        r##""#ff00aa""##,
        r#""FF00AA""#,
        r#""ff00Aa""#,
        r##""#F0A""##,
        r##""#f0a""##,
        r##"{"hex": "#f0a"}"##,
        r#"{"hex": "ff00aa"}"#,
    ] {
        let (c, faults) = decoded(text, |d, v| d.color(v, "fill"));
        assert_eq!(
            (c.as_deref(), faults.len()),
            (Some("#FF00AA"), 0),
            "{text}: {faults:?}"
        );
        let (c, _) = decoded(text, |d, v| {
            let mut c = Rgb::default();
            d.value(v, "fill", &mut c);
            c
        });
        assert_eq!((c.0.as_str(), c.digits()), ("#FF00AA", "FF00AA"));
    }
    for (text, want) in [
        (
            r#""F0A""#,
            "invalid_operation fill: \"F0A\" is not a colour: want #RRGGBB, RRGGBB or #RGB",
        ),
        (r#""red""#, "invalid_operation fill: \"red\" is not"),
        (r#""""#, "invalid_operation fill: \"\" is not"),
        (r###""##FF00AA""###, "invalid_operation fill: "),
        (r##""#FF00AAFF""##, "invalid_operation fill: "),
        (r##""#ÿÿÿ""##, "invalid_operation fill: "),
        (
            r#"{"hex": "red"}"#,
            "invalid_operation fill.hex: \"red\" is not",
        ),
        (r#"{"hex": 5}"#, "invalid_plan fill.hex: expected"),
        (r#"{}"#, "invalid_plan fill.hex: missing field \"hex\""),
        (
            r##"{"hex": "#F0A", "alpha": 1}"##,
            "invalid_plan fill.alpha: unknown field \"alpha\"",
        ),
        (
            "16711680",
            "invalid_plan fill: expected a colour, #RRGGBB, RRGGBB or #RGB, found",
        ),
    ] {
        let (c, faults) = decoded(text, |d, v| d.color(v, "fill"));
        assert_eq!(c, None, "{text}");
        assert!(
            faults.len() == 1 && faults[0].starts_with(want),
            "{text}: {faults:?}"
        );
    }
}

/// One number is all four sides, an object the sides it names, and what is
/// shown is taken back.
#[test]
fn four_sides() {
    let read = |text: &str| {
        decoded(text, |d, v| {
            let mut s = Sides::default();
            d.value(v, "insets", &mut s);
            s
        })
    };
    let (s, faults) = read("4.5");
    assert_eq!((s.given(), faults.len()), ([Some(4.5); 4], 0));
    let (s, faults) = read(r#"{"bottom": 4, "left": 0}"#);
    assert_eq!(s.given(), [Some(0.0), None, None, Some(4.0)]);
    assert_eq!(s.over([1.0, 2.0, 3.0, 9.0]), [0.0, 2.0, 3.0, 4.0]);
    assert!(faults.is_empty());
    let shown = String::from_utf8(marshal(&SidesShown([1.0, 2.0, 3.0, 4.5])).unwrap()).unwrap();
    assert_eq!(shown.trim(), r#"{"left":1,"top":2,"right":3,"bottom":4.5}"#);
    let (s, _) = read(&shown);
    assert_eq!(s.over([0.0; 4]), [1.0, 2.0, 3.0, 4.5]);
    for (text, want) in [
        (
            "[1, 2, 3, 4]",
            "invalid_plan insets: expected a number for all four sides or an object of left, top, right, bottom, found",
        ),
        (
            "{}",
            "invalid_plan insets: give at least one of left, top, right, bottom",
        ),
        (r#"{"l": 1}"#, "invalid_plan insets.l: unknown field \"l\""),
        (r#"{"left": "1"}"#, "invalid_plan insets.left: expected"),
        (r#"{"left": null}"#, "invalid_plan insets.left: null"),
        (
            "1e999",
            "invalid_plan insets: the number 1e999 is out of range",
        ),
    ] {
        let (s, faults) = read(text);
        assert_eq!(s, Sides::default(), "{text}");
        assert!(
            faults.len() == 1 && faults[0].starts_with(want),
            "{text}: {faults:?}"
        );
    }
}

/// A value is taken as results show it and as OOXML spells it; a long
/// enumeration's refusal names the near ones.
#[test]
fn tokens() {
    let names = ["rect", "roundRect", "bentConnector3", "cellIs"];
    for (s, want) in [
        ("rect", Some("rect")),
        ("round_rect", Some("roundRect")),
        ("roundRect", Some("roundRect")),
        ("bent_connector3", Some("bentConnector3")),
        ("cellIs", Some("cellIs")),
        ("RoundRect", None),
        ("Rect", None),
        ("", None),
    ] {
        assert_eq!(token(s, &names), want, "{s}");
    }
    let (t, faults) = decoded(r#""round""#, |d, v| d.token(v, "geom", &names));
    assert_eq!(t, None);
    assert_eq!(
        faults,
        [
            "invalid_operation geom: \"round\" is not one of rect, round_rect, bent_connector3, cell_is"
        ]
    );
    let (_, faults) = decoded("3", |d, v| d.token(v, "geom", &names));
    assert!(
        faults[0].starts_with("invalid_plan geom: expected"),
        "{faults:?}"
    );
    let many: Vec<String> = (0..30).map(|i| format!("shape{i}Rect")).collect();
    let mut many: Vec<&str> = many.iter().map(String::as_str).collect();
    many.push("roundRect");
    assert_eq!(
        not_a_token("rounded", &many),
        "\"rounded\" is not one of the 31 values; near it are round_rect"
    );
    assert_eq!(
        not_a_token("zzz", &many),
        "\"zzz\" is not one of the 31 values"
    );
}

/// The line every format shares: what a plan may write, and the faults.
#[test]
fn lines() {
    assert_eq!(
        decoded(r#""none""#, |d, v| matches!(
            d.line(v, "line", &[]),
            Some(PlanLine::None)
        )),
        (true, vec![])
    );
    let text = r##"{"width": 1.5, "color": "#000", "dash": "dot", "cap": "flat",
        "begin": "triangle", "end": {"arrow": "none", "size": "small"}}"##;
    let v = parse_json(text.as_bytes()).unwrap();
    let mut d = Decoder::new(text.as_bytes());
    let Some(PlanLine::Parts(p)) = d.line(&v, "line", &["cap"]) else {
        panic!("{:?}", d.errs());
    };
    assert!(d.errs().is_empty());
    assert_eq!(p.width, Some(1.5));
    assert_eq!(
        (&*p.color.unwrap().str, &*p.dash.unwrap().str),
        ("#000", "dot")
    );
    assert_eq!(p.more.iter().map(|m| &*m.key).collect::<Vec<_>>(), ["cap"]);
    let (b, e) = (p.begin.unwrap(), p.end.unwrap());
    assert_eq!((&*b.arrow.str, b.size.is_none()), ("triangle", true));
    assert_eq!((&*e.arrow.str, &*e.size.unwrap().str), ("none", "small"));
    // Whether a negative width is taken is the format's to say.
    assert_eq!(
        decoded(r#"{"width": -1}"#, |d, v| match d.line(v, "line", &[]) {
            Some(PlanLine::Parts(p)) => p.width == Some(-1.0),
            _ => false,
        }),
        (true, vec![])
    );
    for (text, want) in [
        (
            r#""solid""#,
            "invalid_operation line: line \"solid\": want \"none\" or an object",
        ),
        (
            "2",
            "invalid_plan line: expected \"none\" or an object, found",
        ),
        (r#"{"w": 1}"#, "invalid_plan line.w: unknown field \"w\""),
        (
            r#"{"cap": "flat"}"#,
            "invalid_plan line.cap: unknown field \"cap\"",
        ),
        (
            r#"{"head": "triangle"}"#,
            "invalid_plan line.head: unknown field \"head\"",
        ),
        (r#"{"width": "1"}"#, "invalid_plan line.width: expected"),
        (
            r#"{"end": 3}"#,
            "invalid_plan line.end: expected \"none\", an arrow name or an object, found",
        ),
        (
            r#"{"end": {"size": 3}}"#,
            "invalid_plan line.end.arrow: missing field \"arrow\"",
        ),
        (
            r#"{"end": {"arrow": 3}}"#,
            "invalid_plan line.end.arrow: expected",
        ),
        (
            r#"{"end": {"arrow": "none", "w": 1}}"#,
            "invalid_plan line.end.w: unknown field \"w\"",
        ),
    ] {
        let (_, faults) = decoded(text, |d, v| d.line(v, "line", &[]).is_some());
        assert!(
            faults.len() == 1 && faults[0].starts_with(want),
            "{text}: {faults:?}"
        );
    }
}
