//! Values given in other forms than the standard one, and the refusals of
//! forms that are not taken.
use crate::testdrawing::{fixture, patched};
use crate::*;

/// Operations on v5-glue that give a value in another form, with the ones
/// that give it in the standard form.
const FORMS: &[[&str; 2]] = &[
    // Lengths with their unit, whatever the plan's.
    [
        r#"{"op":"object.set","at":"page0/s1","box":["1in","25.4mm","2.54cm","36pt"],"line":{"width":"0.5mm"}}"#,
        r#"{"op":"object.set","at":"page0/s1","box":[72,72,72,36],"line":{"width":1.4173228346456692}}"#,
    ],
    [
        r#"{"op":"object.move","at":"page0/s1","dx":"1in","dy":"-0.5in"}"#,
        r#"{"op":"object.move","at":"page0/s1","dx":72,"dy":-36}"#,
    ],
    [
        r#"{"op":"object.add","at":"page0","geom":"polyline","points":[["1in","1in"],[144,"2in"]]}"#,
        r#"{"op":"object.add","at":"page0","geom":"polyline","points":[[72,72],[144,144]]}"#,
    ],
    [
        r#"{"op":"object.set","at":"page0/s1","shadow":{"color":"333333","transparency":50,"offset":["1mm","1mm"]},"text_block":{"insets":{"left":"1cm","right":0,"top":0,"bottom":0}}}"#,
        r#"{"op":"object.set","at":"page0/s1","shadow":{"color":"333333","transparency":50,"offset":[2.8346456692913384,2.8346456692913384]},"text_block":{"insets":{"left":28.346456692913385,"right":0,"top":0,"bottom":0}}}"#,
    ],
    [
        r#"{"op":"page.set","at":"page0","size":["210mm","297mm"]}"#,
        r#"{"op":"page.set","at":"page0","size":[595.2755905511812,841.8897637795276]}"#,
    ],
    [
        r#"{"op":"object.set","at":"page0/s1","line":{"w":2}}"#,
        r#"{"op":"object.set","at":"page0/s1","line":{"width":2}}"#,
    ],
    [
        r#"{"op":"page.add","name":"Two","at":"page0","position":"after"}"#,
        r#"{"op":"page.add","name":"Two","to":"page0","position":"after"}"#,
    ],
    [
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style='font-weight:bold;font-style:italic'>a</span><span style='text-decoration:underline line-through'>b</span></p>"}"#,
        r#"{"op":"text.set","at":"page0/s1","html":"<p><b><i>a</i></b><u><s>b</s></u></p>"}"#,
    ],
    [
        r#"{"op":"object.set","at":"page0/s5","from_glue":"s1:left","to_glue":"s2:right"}"#,
        r#"{"op":"object.set","at":"page0/s5","from_glue":"s1:2","to_glue":"s2:2"}"#,
    ],
    [
        r#"{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:right","to_glue":"s2:left"}"#,
        r#"{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:1","to_glue":"s2:1"}"#,
    ],
    [
        r#"{"op":"object.set","at":"page0/s5","from_glue":"page0/s1:2","to_glue":"page0/s2:right"}"#,
        r#"{"op":"object.set","at":"page0/s5","from_glue":"s1:2","to_glue":"s2:2"}"#,
    ],
    [
        r#"{"op":"object.add","at":"page0","kind":"connector","from_glue":"page0/s1:1","to_glue":"page0/s2:1"}"#,
        r#"{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:1","to_glue":"s2:1"}"#,
    ],
    [
        r#"{"op":"object.set","at":"page0/s1","rot":90},{"op":"object.set","at":"page0/s5","from_glue":"s1:top","to_glue":"s1:bottom"}"#,
        r#"{"op":"object.set","at":"page0/s1","rot":90},{"op":"object.set","at":"page0/s5","from_glue":"s1:2","to_glue":"s1:1"}"#,
    ],
    [
        r#"{"op":"object.set","at":"page0/s1","flip_h":true},{"op":"object.set","at":"page0/s5","from_glue":"s1:left"}"#,
        r#"{"op":"object.set","at":"page0/s1","flip_h":true},{"op":"object.set","at":"page0/s5","from_glue":"s1:1"}"#,
    ],
    [
        r#"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.add","at":"page0","kind":"connector","from_glue":"$r:bottom","to_glue":"s2:left"}"#,
        r#"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.add","at":"page0","kind":"connector","from_glue":"$r:3","to_glue":"s2:1"}"#,
    ],
    [
        r#"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.set","at":"page0/s5","from":[60,35],"from_glue":"$r:right"}"#,
        r#"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.set","at":"page0/s5","from":[60,35],"from_glue":"$r:2"}"#,
    ],
    [
        r##"{"op":"object.set","at":"page0/s1","fill":"#ffcc00"}"##,
        r##"{"op":"object.set","at":"page0/s1","fill":{"hex":"#FFCC00"}}"##,
    ],
    [
        r##"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"fill":"#FFFFFF"}"##,
        r##"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"fill":{"hex":"#FFFFFF"}}"##,
    ],
    [
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style='font-family:Calibri'>x</span></p>"}"#,
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style=\"font-family:'Calibri'\">x</span></p>"}"#,
    ],
    [
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style='font-family: Segoe UI 2'>x</span></p>"}"#,
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style=\"font-family:'Segoe UI 2'\">x</span></p>"}"#,
    ],
    [
        r##"{"op":"object.set","at":"page0/s1","fill":"FFCC00","line":{"color":"#0f0"}}"##,
        r##"{"op":"object.set","at":"page0/s1","fill":{"hex":"#ffcc00"},"line":{"color":"#00FF00"}}"##,
    ],
    [
        r##"{"op":"object.set","at":"page0/s1","fill":{"pattern":"grid","hex":"ff0000","bg":"#0f0"}}"##,
        r##"{"op":"object.set","at":"page0/s1","fill":{"pattern":"grid","hex":"#FF0000","bg":{"hex":"#00FF00"}}}"##,
    ],
    [
        r##"{"op":"object.set","at":"page0/s1","shadow":{"color":{"hex":"123456"},"transparency":0,"offset":[2,2]},"text_block":{"background":{"hex":"#abc","transparency":40}}}"##,
        r##"{"op":"object.set","at":"page0/s1","shadow":{"color":"#123456","transparency":0,"offset":[2,2]},"text_block":{"background":{"hex":"#AABBCC","transparency":40}}}"##,
    ],
    [
        r##"{"op":"page.set","at":"page0","layers":[{"name":"A","color":"#abc"}]}"##,
        r##"{"op":"page.set","at":"page0","layers":[{"name":"A","color":{"hex":"AABBCC"}}]}"##,
    ],
    [
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style='color:#abc'>x</span></p>"}"#,
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style='color:AABBCC'>x</span></p>"}"#,
    ],
    [
        r#"{"op":"object.set","at":"page0/s5","line":{"width":2,"begin":"dot","end":{"arrow":"triangle","size":3}}}"#,
        r#"{"op":"object.set","at":"page0/s5","line":{"width":2,"begin":{"arrow":"dot"},"end":{"arrow":"4","size":3}}}"#,
    ],
];

/// Operations on a fixture that give a value in a form that is not taken,
/// with what the error says.
const REFUSALS: &[[&str; 3]] = &[
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","from_glue":"s1:top"}"#,
        "page0/s1 has no connection point on its top: it has 1 right, 2 left",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","to_glue":"s3:top"}"#,
        "page0/s3 has no connection point on its top: it has no connection points",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","from_glue":"s1:0"}"#,
        "page0/s1 has no connection point 0, they count from 1: it has 1 right, 2 left",
    ],
    [
        "v5-glue",
        r#"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.add","at":"page0","kind":"connector","from_glue":"$r:0","to":[300,300]}"#,
        "has no connection point 0, they count from 1: it has 1 top, 2 right, 3 bottom, 4 left",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","from_glue":"s1:5"}"#,
        "connection point 5 of page0/s1 is not found: it has 1 right, 2 left",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","to_glue":"s99:top"}"#,
        "no shape page0/s99: not found",
    ],
    [
        "v2-master",
        r#"{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:right","to":[300,300]}"#,
        "page0/s1 has no connection point on its right: it has 1",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","to_glue":"page1/s1:2"}"#,
        "page1/s1 is not on page0, the connector's page: glue stays on one page",
    ],
    [
        "v5-glue",
        r#"{"op":"page.add","name":"N","as":"p"},{"op":"object.add","at":"$p","kind":"connector","from_glue":"page0/s1:2","to":[300,300]}"#,
        "page0/s1 is not on page1, the connector's page: glue stays on one page",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","to_glue":"page0/s1~2:1"}"#,
        "must be s12:3, s12:top, s12, $name:3 or none",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","to_glue":"page0:1"}"#,
        "must be s12:3, s12:top, s12, $name:3 or none",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","to_glue":"s1:00"}"#,
        "must be s12:3, s12:top, s12, $name:3 or none",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","to_glue":"s1:Top"}"#,
        "must be s12:3, s12:top, s12, $name:3 or none",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","to_glue":"s1:middle"}"#,
        "must be s12:3, s12:top, s12, $name:3 or none",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s1","fill":"red"}"#,
        "\"red\" is not a colour: want #RRGGBB, RRGGBB or #RGB",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s1","fill":3}"#,
        "expected \"none\", a colour as \"#RRGGBB\", or an object, found a number",
    ],
    [
        "v5-glue",
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style='font-family:Calibri, Arial'>x</span></p>"}"#,
        "font-family:Calibri, Arial: want the name of one font, such as 'Calibri'",
    ],
    [
        "v5-glue",
        r#"{"op":"text.set","at":"page0/s1","html":"<p><span style='font-family:Serif'>x</span></p>"}"#,
        "font-family:Serif: want the name of one font, such as 'Calibri'",
    ],
    [
        "v5-glue",
        r#"{"op":"text.set","at":"page0/s1","html":"<p style='font-family:Calibri'>x</p>"}"#,
        "paragraph style property font-family is not in the text grammar: put it on a <span> in the paragraph",
    ],
    [
        "v5-glue",
        r#"{"op":"object.set","at":"page0/s5","line":{"w":2,"width":3}}"#,
        "ops[0].line.",
    ],
];

/// form_run applies the operations plan to a fixture and returns the
/// output's bytes, or the error.
fn form_run(name: &str, plan: &str) -> std::result::Result<Vec<u8>, String> {
    let (plan, errs) = vsdx_ops::parse_plan(format!("{{\"ops\":[{plan}]}}").as_bytes());
    if !errs.is_empty() {
        return Err(errs.to_string());
    }
    let d = fixture(name);
    let opt = Options {
        out: d.dir.file("out.vsdx"),
        ..Default::default()
    };
    run(&d.path, plan.as_ref(), &opt).map_err(|err| err.to_string())?;
    Ok(std::fs::read(&opt.out).unwrap())
}

/// A value in another form writes what the standard form writes.
#[test]
fn short_forms() {
    for [form, standard] in FORMS {
        let want = form_run("v5-glue", standard).unwrap();
        assert!(form_run("v5-glue", form).as_ref() == Ok(&want), "{form}");
    }
}

/// What the refusals of a form say.
#[test]
fn form_refusals() {
    for [name, plan, want] in REFUSALS {
        let err = form_run(name, plan).unwrap_err();
        assert!(err.contains(want), "{plan}: {err}");
    }
}

/// The hint of a refused whole-shape glue names the Dynamic connector
/// master only when the drawing has it.
#[test]
fn whole_glue_hint() {
    let named = "NameU='Pair' IsCustomNameU='1' Name='Pair'";
    let pin = "<Cell N='PinX' V='1'/>";
    let plain = r#"glue to a connection point or side, as "s1:top""#;
    let both =
        format!(r#"{plain}, or add the connector with object.add master "Dynamic connector""#);
    let trigger = "<Cell N='BegTrigger' V='1' F='_XFTRIGGER(EventXFMod)'/>";
    for (cell, want) in [("", plain), (trigger, &both)] {
        let d = patched(
            "v2-master",
            &[
                (
                    "visio/masters/masters.xml",
                    named,
                    &named.replace("Pair", "Dynamic connector"),
                ),
                ("visio/masters/master2.xml", pin, &format!("{pin}{cell}")),
            ],
        );
        let plan = br#"{"ops":[{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1","to":[300,300]}]}"#;
        let (plan, _) = vsdx_ops::parse_plan(plan);
        let opt = Options {
            out: d.dir.file("out.vsdx"),
            ..Default::default()
        };
        let err = run(&d.path, plan.as_ref(), &opt).unwrap_err();
        let err = err.downcast_ref::<cli::Error>().unwrap();
        assert_eq!(err.hint, *want);
        assert!(
            err.message
                .starts_with("the connector is not from a master")
        );
    }
}

/// The hint of a refused whole-shape glue names what the target has, and a
/// missing target is not_found.
#[test]
fn whole_glue_hint_target() {
    let at = |x: &str| format!("IX='0'><Cell N='X' V='{x}'/>");
    let same = [at("1"), at("1")];
    // Both points of s2, whose X cells have this between them.
    let between = "<Cell N='Y' V='0.25'/><Cell N='DirX' V='0'/><Cell N='DirY' V='0'/><Cell N='Type' V='0'/><Cell N='AutoGen' V='0'/></Row><Row T='Connection' IX='1'>";
    let both = |a: &str, b: &str| format!("{}{between}<Cell N='X' V='{b}'/>", at(a));
    let failed = cli::CODE_OPERATION_FAILED;
    for (ops, [old, new], code, want) in [
        (
            r#"{"op":"object.set","at":"page0/s4","to_glue":"s2"}"#,
            &[both("0", "1"), both("0.5", "0.5")],
            failed,
            r#"glue to a connection point, as "s2:1""#,
        ),
        (
            r#"{"op":"object.set","at":"page0/s4","from_glue":"s1"}"#,
            &same,
            failed,
            r#"glue to a connection point or side, as "s1:right""#,
        ),
        (
            r#"{"op":"object.set","at":"page0/s4","from_glue":"s1"}"#,
            &[at("1"), at("0")],
            failed,
            r#"glue to a connection point or side, as "s1:left""#,
        ),
        (
            r#"{"op":"object.set","at":"page0/s4","to_glue":"s3"}"#,
            &same,
            failed,
            r#"page0/s3 has no connection points: give the position of the end in "to" instead of "to_glue""#,
        ),
        (
            r#"{"op":"object.add","at":"page0","kind":"connector","from_glue":"s99","to":[300,300]}"#,
            &same,
            cli::CODE_NOT_FOUND,
            "",
        ),
    ] {
        let d = patched("v5-glue", &[("visio/pages/page1.xml", old, new)]);
        let (plan, _) = vsdx_ops::parse_plan(format!("{{\"ops\":[{ops}]}}").as_bytes());
        let opt = Options {
            out: d.dir.file("out.vsdx"),
            ..Default::default()
        };
        let err = run(&d.path, plan.as_ref(), &opt).unwrap_err();
        let err = err.downcast_ref::<cli::Error>().unwrap();
        assert_eq!(
            (err.code.as_str(), err.hint.as_str()),
            (code, want),
            "{ops}"
        );
    }
}

/// The result names the side each glued end landed on, and none for
/// whole-shape glue and a point on no side.
#[test]
fn glue_sides() {
    let plan = br#"{"ops":[{"op":"object.set","at":"page0/s3","to_glue":"s1:2"},{"op":"object.set","at":"page0/s5","from_glue":"s2:1","to_glue":"s1:right"}]}"#;
    let d = fixture("v5-glue");
    let (plan, _) = vsdx_ops::parse_plan(plan);
    let opt = Options {
        out: d.dir.file("out.vsdx"),
        ..Default::default()
    };
    let r = run(&d.path, plan.as_ref(), &opt).unwrap();
    let got = String::from_utf8(cli::marshal(&r.changed).unwrap()).unwrap();
    for want in [
        r#""from_glue":"s1","to_glue":"s1:2","to_side":"left","fill""#,
        r#""from_glue":"s2:1","to_glue":"s1:1","from_side":"left","to_side":"right","fill""#,
    ] {
        assert!(got.contains(want), "changed {got}, want {want}");
    }
}

/// read --detail sites gives each connection site its number, and its
/// side where it lies on one.
#[test]
fn site_objects() {
    let opt = vsdx_read::Options {
        detail: "sites".into(),
        ..Default::default()
    };
    for (name, want) in [
        (
            "v5-glue",
            r#""sites":[{"n":1,"at":[180,144],"side":"right"},{"n":2,"at":[108,144],"side":"left"}]"#,
        ),
        (
            "v2-master",
            r#""sites":[{"n":1,"at":[144,117],"side":"top"}]"#,
        ),
    ] {
        let input = std::fs::read(&fixture(name).path).unwrap();
        let page = vsdx_read::page(&input[..], "", "page0", &opt).unwrap();
        let page = String::from_utf8(page).unwrap();
        assert!(page.contains(want), "{name}: {page}, want {want}");
    }
}

/// A name that several masters or layers have is ambiguous, with how many
/// there are and what tells them apart; a layer list as read shows it is
/// still no change.
#[test]
fn names_that_match_twice() {
    let refuse = |d: &crate::testdrawing::Drawing, op: &str| {
        let (plan, _) = vsdx_ops::parse_plan(format!("{{\"ops\":[{op}]}}").as_bytes());
        let opt = Options {
            out: d.dir.file("out.vsdx"),
            ..Default::default()
        };
        let res = run(&d.path, plan.as_ref(), &opt).map(|res| res.changed.len());
        res.map_err(|err| {
            let e = err.downcast_ref::<cli::Error>().unwrap().clone();
            (e.code, e.path, e.matches, e.hint)
        })
    };
    let d = patched(
        "v2-master",
        &[(
            "visio/masters/masters.xml",
            "NameU='Pair' IsCustomNameU='1' Name='Pair'",
            "NameU='Process' IsCustomNameU='1' Name='Pair'",
        )],
    );
    let add = r#"{"op":"object.add","at":"page0","master":"Process","box":[10,10,50,50]}"#;
    assert_eq!(
        refuse(&d, add),
        Err((
            cli::CODE_AMBIGUOUS.to_string(),
            "ops[0].master".to_string(),
            2,
            "give the address of one: master2, master3".to_string()
        ))
    );
    assert_eq!(refuse(&d, &add.replace("Process", "master3")), Ok(3));
    assert_eq!(refuse(&d, &add.replace("Process", "Pair")), Ok(3));

    // Two layers named Flowchart, and s1 in both, then in the second alone.
    let two = (
        "visio/pages/pages.xml",
        "V='Connector'/><Cell N='Color'",
        "V='Flowchart'/><Cell N='Color'",
    );
    let second = (
        "visio/pages/page1.xml",
        "N='LayerMember' V='0;1'",
        "N='LayerMember' V='1'",
    );
    let (one, both) = (
        r#"["page0/layer:Flowchart"]"#,
        r#"["page0/layer:Flowchart","page0/layer:Flowchart"]"#,
    );
    for (edits, list, want) in [
        (&[two][..], both, Ok(0)),
        (&[two, second], one, Ok(0)),
        (&[two, second], "[]", Ok(1)),
        (
            &[
                two,
                (
                    "visio/pages/page1.xml",
                    "N='LayerMember' V='0;1'",
                    "N='LayerMember' V=''",
                ),
            ],
            one,
            Err((
                cli::CODE_AMBIGUOUS.to_string(),
                "ops[0].layers[0]".to_string(),
                2,
                "rename one with page.set, whose layers name each by its index (0, 1)".to_string(),
            )),
        ),
    ] {
        let d = patched("v8-pages", edits);
        let set = format!(r#"{{"op":"object.set","at":"page0/s1","layers":{list}}}"#);
        assert_eq!(refuse(&d, &set), want, "{list}");
    }
}

/// A link to a file is not written as a new one, nor a new text with a
/// control character or a name of another form; what the shape stores is kept
/// in the list as read shows it, and beside a new link.
#[test]
fn stored_links_are_kept() {
    let row = "<Row N='Row_1'><Cell N='Description' V='go'/><Cell N='Address' V=''/>";
    let set = |d: &crate::testdrawing::Drawing, links: &str| {
        let op = format!(r#"{{"op":"object.set","at":"page0/s2","hyperlinks":{links}}}"#);
        let (plan, errs) = vsdx_ops::parse_plan(format!("{{\"ops\":[{op}]}}").as_bytes());
        assert!(errs.is_empty(), "{errs}");
        let opt = Options {
            out: d.dir.file("out.vsdx"),
            ..Default::default()
        };
        let res = run(&d.path, plan.as_ref(), &opt).map(|res| res.changed.len());
        res.map_err(|err| err.to_string())
    };
    for (stored, shown) in [
        (
            r"<Row N='Row_1'><Cell N='Description' V='a&#10;b'/><Cell N='Address' V='..\a.vsdx'/>",
            r#"{"name":"Row_1","address":"..\\a.vsdx","sub_address":"Page-2","description":"a\nb"}"#,
        ),
        (
            r"<Row N='Row 1'><Cell N='Description' V='go'/><Cell N='Address' V='file:///x'/>",
            r#"{"name":"Row 1","address":"file:///x","sub_address":"Page-2","description":"go"}"#,
        ),
    ] {
        let d = patched("v20-refs", &[("visio/pages/page1.xml", row, stored)]);
        assert_eq!(set(&d, &format!("[{shown}]")), Ok(0), "{shown}");
        let more = format!(r#"[{shown},{{"name":"B","address":"https://example.com"}}]"#);
        assert_eq!(set(&d, &more), Ok(1), "{shown}");
    }
    let d = fixture("v20-refs");
    for (link, want) in [
        (
            r#"{"address":"file:///x"}"#,
            r#"ops[0].hyperlinks[0].address: address "file:///x": a new"#,
        ),
        (
            r#"{"description":"a\nb"}"#,
            "ops[0].hyperlinks[0].description",
        ),
        (r#"{"name":"Row 1"}"#, "ops[0].hyperlinks[0].name"),
        (
            r#"{"name":"Row_2"},{}"#,
            "ops[0].hyperlinks[1]: hyperlink row Row_2 is given twice",
        ),
    ] {
        let got = set(&d, &format!("[{link}]")).unwrap_err();
        assert!(got.contains(want), "{link}: {got}");
    }
}

/// Read shows a plain colour as its string, and an object only where
/// there is more to say.
#[test]
fn shown_colors() {
    let plan = r##"
        {"op":"page.set","at":"page0","layers":[{"name":"A","color":"#abc"},{"name":"B","color":{"hex":"#010203","transparency":40}}]},
        {"op":"object.set","at":"page0/s1","fill":"ff0000","line":{"color":"0000ff"},"shadow":{"color":"#0f0","transparency":25,"offset":[2,2]},"text_block":{"background":{"hex":"#010203","transparency":40}}},
        {"op":"object.set","at":"page0/s2","fill":{"pattern":"grid","hex":"#f00","bg":"#fff"},"text_block":{"background":"#010203"}}"##;
    let page = crate::numbers_test::read_page(&form_run("v5-glue", plan).unwrap());
    for want in [
        r##""color":"#AABBCC""##,
        r##""color":{"hex":"#010203","transparency":40}"##,
        r##""fill":"#FF0000""##,
        r##""color":"#0000FF""##,
        r##""shadow":{"color":"#00FF00","transparency":25,"##,
        r##""background":{"hex":"#010203","transparency":40}"##,
        r##""fill":{"hex":"#FF0000","pattern":"grid","bg":"#FFFFFF"}"##,
        r##""background":"#010203""##,
    ] {
        assert!(page.contains(want), "{want}: {page}");
    }
}

/// A four-sided value is one number or any of its sides; a side left out
/// keeps its value, and read shows all four.
#[test]
fn four_sides() {
    let png = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/vsdx/v15-foreign/visio/media/image1.png"
    );
    let set = |op: &str| {
        let ops = format!(
            r#"{{"op":"object.add","at":"page0","kind":"picture","image":"{png}","pin":[300,300],"as":"p"}},
            {{"op":"object.set","at":"$p","crop":{{"left":10,"right":5.5}}}},{op}"#
        );
        form_run("v5-glue", &ops).map(|b| crate::numbers_test::read_page(&b))
    };
    let shows = |op: &str, want: &str| {
        let page = set(op).unwrap();
        assert!(page.contains(want), "{op}: {page}, want {want}");
    };
    shows(
        r#"{"op":"object.set","at":"$p","crop":{"top":20}}"#,
        r#""crop":{"left":10,"top":20,"right":5.5,"bottom":0}"#,
    );
    shows(
        r#"{"op":"object.set","at":"$p","crop":25}"#,
        r#""crop":{"left":25,"top":25,"right":25,"bottom":25}"#,
    );
    shows(
        r#"{"op":"object.set","at":"$p","crop":{"left":-50,"right":120}}"#,
        r#""crop":{"left":-50,"top":0,"right":120,"bottom":0}"#,
    );
    shows(
        r#"{"op":"object.set","at":"$p","crop":-10000}"#,
        r#""crop":{"left":-10000,"top":-10000,"right":-10000,"bottom":-10000}"#,
    );
    shows(
        r#"{"op":"object.set","at":"page0/s1","text_block":{"insets":3}},{"op":"object.set","at":"page0/s1","text_block":{"insets":{"bottom":7}}}"#,
        r#""insets":{"left":3,"top":3,"right":3,"bottom":7}"#,
    );
    assert!(
        !set(r#"{"op":"object.set","at":"$p","crop":0}"#)
            .unwrap()
            .contains("crop")
    );
    for (op, want) in [
        (
            r#"{"op":"object.set","at":"$p","crop":{"left":95}}"#,
            "a crop of left 95, top 0, right 5.5, bottom 0 percent",
        ),
        (
            r#"{"op":"object.set","at":"$p","crop":{"left":10001}}"#,
            "ops[2].crop.left: 10001: a crop side is from -10000 to 10000 percent",
        ),
        (
            r#"{"op":"object.set","at":"$p","crop":[1,2,3,4]}"#,
            "expected a number for all four sides or an object of left, top, right, bottom, found a list",
        ),
        (
            r#"{"op":"object.set","at":"$p","crop":{}}"#,
            "give at least one of left, top, right, bottom",
        ),
        (
            r#"{"op":"object.set","at":"page0/s1","text_block":{"insets":-1}}"#,
            "ops[2].text_block.insets: -1: an inset is 0 or more",
        ),
        (
            r#"{"op":"object.set","at":"page0/s1","text_block":{"margins":1}}"#,
            "unknown field \"margins\"",
        ),
    ] {
        let err = set(op).unwrap_err();
        assert!(err.contains(want), "{op}: {err}");
    }
}

/// A link stored without a name is shown under the name its place gives,
/// is kept when the list is sent back with another link, and a link read
/// cannot show is not dropped by a new list.
#[test]
fn links_without_a_name_are_kept() {
    let row = "<Row N='Row_1'><Cell N='Description' V='go'/><Cell N='Address' V=''/>";
    let link = |id: &str, url: &str| format!("<Row{id}><Cell N='Address' V='{url}'/></Row>");
    let set = |d: &crate::testdrawing::Drawing, links: &str| {
        let op = format!(r#"{{"op":"object.set","at":"page0/s2","hyperlinks":{links}}}"#);
        let (plan, errs) = vsdx_ops::parse_plan(format!("{{\"ops\":[{op}]}}").as_bytes());
        assert!(errs.is_empty(), "{errs}");
        let opt = Options {
            out: d.dir.file("out.vsdx"),
            ..Default::default()
        };
        let res = run(&d.path, plan.as_ref(), &opt).map(|res| res.changed.len());
        res.map_err(|err| err.to_string())
    };
    // One with neither a name nor an index, one with an index, and one named
    // as the first would be.
    let before = link("", "https://a.example")
        + &link(" IX='4'", "https://b.example")
        + &link(" N='Row_2'", "https://c.example");
    let d = patched(
        "v20-refs",
        &[("visio/pages/page1.xml", row, &(before + row))],
    );
    let shown = r#"{"name":"Row_3","address":"https://a.example"},{"name":"Row_4","address":"https://b.example"},{"name":"Row_2","address":"https://c.example"},{"name":"Row_1","sub_address":"Page-2","description":"go"}"#;
    let read = |path: &str, links: &str| {
        let page = crate::numbers_test::read_page(&std::fs::read(path).unwrap());
        assert!(
            page.contains(&format!(r#""hyperlinks":[{links}]"#)),
            "{page}"
        );
    };
    read(&d.path, shown);
    assert_eq!(set(&d, &format!("[{shown}]")), Ok(0));
    let more = format!(r#"{shown},{{"name":"B","address":"https://d.example"}}"#);
    assert_eq!(set(&d, &format!("[{more}]")), Ok(1));
    read(&d.dir.file("out.vsdx"), &more);

    let twice = link(" N='Row_1'", "https://a.example") + row;
    let d = patched("v20-refs", &[("visio/pages/page1.xml", row, &twice)]);
    let got = set(&d, "[]").unwrap_err();
    assert!(
        got.contains("ops[0].hyperlinks: page0/s2 stores 1 hyperlink that read does not show"),
        "{got}"
    );
    let full = vsdx_read::Options {
        detail: "full".into(),
        ..Default::default()
    };
    let data = std::fs::read(&d.path).unwrap();
    let page = vsdx_read::page(&data, "sha256:x", "page0", &full).unwrap();
    let page = String::from_utf8(page).unwrap();
    assert!(page.contains("1 more stored"), "{page}");

    // A second section goes with the first, and a formula is named by the
    // name its link is shown under.
    let own = format!(
        "{}</Section><Section N='Hyperlink'>{row}",
        link("", "https://a.example")
    );
    let d = patched("v20-refs", &[("visio/pages/page1.xml", row, &own)]);
    let one = r#"{"name":"A","address":"https://a.example"}"#;
    assert_eq!(set(&d, &format!("[{one}]")), Ok(1));
    read(&d.dir.file("out.vsdx"), one);
    let bound = "<Row><Cell N='Address' V='' F='User.a'/></Row>".to_string() + row;
    let d = patched("v20-refs", &[("visio/pages/page1.xml", row, &bound)]);
    let got = set(&d, "[]").unwrap_err();
    assert!(got.contains("Hyperlink.Row_2.Address"), "{got}");
}

/// object.duplicate names the copy, whatever it is; without name it has the
/// original's. A connector and a group show no fill, and a group no line,
/// that only a style gives them, and the ones they are given.
#[test]
fn named_copies_and_unpainted_objects() {
    let page = |more: &str| {
        let ops = format!(
            r#"{{"op":"object.add","at":"page0","geom":"rect","box":[9,9,50,50],"name":"Box","as":"r"}},
            {{"op":"object.duplicate","at":"$r","as":"d"}},
            {{"op":"object.duplicate","at":"$r","name":"Copy","dx":9}},
            {{"op":"object.add","at":"page0","kind":"connector","from":[80,80],"to":[90,90],"name":"Wire","as":"c"}},
            {{"op":"object.group","at":["$r","$d"],"name":"Pair","as":"g"}}{more}"#
        );
        crate::numbers_test::read_page(&form_run("v5-glue", &ops).unwrap())
    };
    let object = |page: &str, name: &str| {
        let from = page.find(&format!(r#""name":"{name}""#)).expect(name);
        let end = page[from..]
            .find(r#"},{"id""#)
            .map_or(page.len(), |n| from + n);
        page[from..end].to_string()
    };
    let plain = page("");
    assert_eq!(plain.matches(r#""name":"Box""#).count(), 2, "{plain}");
    assert!(object(&plain, "Copy").contains(r#""box":[18,9,50,50],"fill""#));
    assert!(!object(&plain, "Wire").contains("fill"), "{plain}");
    let pair = object(&plain, "Pair");
    assert!(!pair.contains("fill") && !pair.contains("line"), "{pair}");
    let set = page(
        r##",{"op":"object.set","at":"$g","fill":"#010203","line":{"width":3}},{"op":"object.set","at":"$c","fill":"#040506"}"##,
    );
    assert!(object(&set, "Pair").contains(r##""fill":"#010203","line":{"width":3"##));
    assert!(object(&set, "Wire").contains(r##""fill":"#040506""##));
    for (name, want) in [("Photo", 1), ("", 0)] {
        let ops = format!(r#"{{"op":"object.duplicate","at":"page1/s1","name":"{name}"}}"#);
        let bytes = form_run("v20-refs", &ops).unwrap();
        let mut page = Vec::new();
        let o = vsdx_read::Options::default();
        vsdx_read::write_page(&mut page, &bytes, "", "page1", &o).unwrap();
        let page = String::from_utf8(page).unwrap();
        let shown = page.matches(r#""name":"Photo""#).count();
        assert_eq!(shown, want, "{page}");
    }
}

/// changed has everything read shows differently, once, as read shows it, and
/// nothing else; deleted has what the input had and the plan removed.
#[test]
fn what_an_edit_result_holds() {
    let (dir, lists) = (fixture("v5-glue"), |s: &str| s.replace('\'', "\""));
    let run = |input: &[u8], ops: &str| {
        let (plan, errs) = vsdx_ops::parse_plan(format!(r#"{{"ops":[{ops}]}}"#).as_bytes());
        assert!(errs.is_empty(), "{errs}");
        let (path, out) = (dir.dir.file("in.vsdx"), dir.dir.file("out.vsdx"));
        std::fs::write(&path, input).unwrap();
        let opt = Options {
            out: out.clone(),
            ..Default::default()
        };
        let res = crate::run(&path, plan.as_ref(), &opt).unwrap();
        let changed: Vec<String> = res
            .changed
            .iter()
            .map(|raw| {
                let entry = gostd::json::raw_object(raw).unwrap();
                let show = |k| {
                    entry
                        .get(k)
                        .map(|v| String::from_utf8_lossy(v).into_owned())
                };
                let was = show("was").map_or(String::new(), |was| format!("<{was}"));
                (show("id").unwrap() + &was).replace('"', "")
            })
            .collect();
        (changed.join(" "), res.deleted.join(" "), out)
    };
    let glue = std::fs::read(fixture("v5-glue").path).unwrap();
    let layered = run(
        &glue,
        &lists(
            "{'op':'page.set','at':'page0','layers':[{'name':'A'},{'name':'B'},{'name':'C'}]},{'op':'object.set','at':'page0/s1','layers':['page0/layer:A']},{'op':'prop.add','at':'page0/s1','name':'P','type':'string','value':'1'}",
        ),
    );
    assert_eq!(
        (&*layered.0, &*layered.1),
        (
            "page0/layer:A page0/layer:B page0/layer:C page0/s1 page0/s1/prop:P",
            ""
        )
    );
    let layered = std::fs::read(layered.2).unwrap();
    for (ops, changed, deleted) in [
        // A rename has was; the object on the layer shows its new name.
        (
            "{'op':'page.set','at':'page0','layers':[{'index':0,'name':'Z'},{'index':1},{'index':2}]}",
            "page0/layer:Z<page0/layer:A page0/s1",
            "",
        ),
        // Names exchanged, then one layer renamed again.
        (
            "{'op':'page.set','at':'page0','layers':[{'index':0,'name':'B'},{'index':1,'name':'A'},{'index':2}]},{'op':'page.set','at':'page0','layers':[{'index':0,'name':'D'},{'index':1},{'index':2}]}",
            "page0/layer:D<page0/layer:A page0/layer:A<page0/layer:B page0/s1",
            "",
        ),
        // One removed, and another takes its name.
        (
            "{'op':'page.set','at':'page0','layers':[{'index':0},{'index':2,'name':'B'}]}",
            "page0/layer:B<page0/layer:C",
            "page0/layer:B",
        ),
        // A new one made and removed.
        (
            "{'op':'page.set','at':'page0','layers':[{'index':0},{'index':1},{'index':2},{'name':'N'}]},{'op':'page.set','at':'page0','layers':[{'index':0},{'index':1},{'index':2}]},{'op':'object.set','at':'page0/s2','name':'X'}",
            "page0/s2",
            "",
        ),
        (
            "{'op':'prop.set','at':'page0/s1/prop:P','value':'2'}",
            "page0/s1/prop:P",
            "",
        ),
        (
            "{'op':'prop.delete','at':'page0/s1/prop:P'}",
            "",
            "page0/s1/prop:P",
        ),
        (
            "{'op':'object.set','at':'page0/s1','name':'X'},{'op':'object.move','at':'page0/s1','dx':3}",
            "page0/s1 page0/s5",
            "",
        ),
        // The connectors a removed shape was glued to.
        (
            "{'op':'object.delete','at':'page0/s2'}",
            "page0/s3 page0/s6",
            "page0/s2",
        ),
        (
            "{'op':'document.set_properties','title':'T'}",
            "document",
            "",
        ),
        (
            "{'op':'page.add','name':'New','as':'n'},{'op':'object.add','at':'$n','geom':'rect','box':[1,1,9,9]},{'op':'object.add','at':'$n','geom':'rect','box':[1,1,9,9],'as':'x'},{'op':'object.delete','at':'$x'}",
            "page1 page1/s1",
            "",
        ),
        // In the order read shows them, whatever the plan's.
        (
            "{'op':'prop.add','at':'page0/s2','name':'Q','type':'string'},{'op':'object.move','at':'page0/s2','dx':3},{'op':'object.set','at':'page0/s1','name':'X'},{'op':'object.delete','at':'page0/s6'},{'op':'object.delete','at':'page0/s4'},{'op':'document.set_properties','title':'T'}",
            "document page0/s1 page0/s2 page0/s2/prop:Q page0/s3",
            "page0/s4 page0/s6",
        ),
        (
            "{'op':'page.set','at':'page0','size':[612,700]}",
            "page0 page0/s1 page0/s2 page0/s3 page0/s4 page0/s5 page0/s6",
            "",
        ),
    ] {
        let got = run(&layered, &lists(ops));
        assert_eq!((&*got.0, &*got.1), (changed, deleted), "{ops}");
    }
    let refs = std::fs::read(fixture("v20-refs").path).unwrap();
    for (ops, changed) in [
        (
            "{'op':'page.rename','at':'page1','name':'Zed'}",
            "page0/s2 page1 page2/s1",
        ),
        (
            "{'op':'page.reorder','at':'page0','to':'page1','position':'after'}",
            "page0",
        ),
        (
            "{'op':'object.reorder','at':'page0/s1','to':'front'}",
            "page0/s1",
        ),
    ] {
        assert_eq!(run(&refs, &lists(ops)).0, changed, "{ops}");
    }
}

/// An object the plan changed whose text box is lower than a line or narrower
/// than a character, or whose insets fill it, is a hazard; one with room and
/// a connector are not.
#[test]
fn text_that_cannot_fit() {
    let shape = |w: f64, h: f64, more: &str| {
        format!(
            r#"{{"op":"object.add","at":"page0","geom":"rect","box":[9,9,{w},{h}],"html":"<p>Wide</p>"{more}}}"#
        )
    };
    let found = |ops: &str| {
        let (res, _) = crate::refs_test::run_on(fixture("v5-glue"), ops).unwrap();
        let kinds = res
            .hazards
            .into_iter()
            .filter(|h| h.kind == "text_overflow");
        kinds.map(|h| (h.at, h.reason, h.new)).collect::<Vec<_>>()
    };
    let hazard = |reason: &str| vec![("page0/s10".to_string(), reason.to_string(), true)];
    assert_eq!(found(&shape(80.0, 40.0, "")), []);
    // No insets; the text is 12 points high.
    assert_eq!(found(&shape(80.0, 12.0, "")), []);
    assert_eq!(found(&shape(80.0, 11.0, "")), hazard("box"));
    assert_eq!(found(&shape(3.0, 40.0, "")), []);
    assert_eq!(found(&shape(2.0, 40.0, "")), hazard("box"));
    let insets = r#","text_block":{"insets":{"left":40,"right":40,"top":0,"bottom":0}}"#;
    assert_eq!(found(&shape(80.0, 40.0, insets)), hazard("insets"));
    let wire = r#"{"op":"object.add","at":"page0","kind":"connector","from":[80,80],"to":[90,80]},{"op":"text.set","at":"page0/s10","html":"<p>Wide</p>"}"#;
    assert_eq!(found(wire), []);
}

/// A shape without connection points says how a connector can end at it; one
/// that has points lists them.
#[test]
fn glue_where_there_is_no_point() {
    for (glue, want) in [
        ("s6:1", r#""page0/s6" glues to the whole shape"#),
        ("s6:left", r#"given in "to""#),
        ("s2:9", ""),
    ] {
        let op = format!(r#"{{"op":"object.set","at":"page0/s5","to_glue":"{glue}"}}"#);
        let err = crate::refs_test::run_on(fixture("v5-glue"), &op)
            .err()
            .unwrap();
        let (code, hint) = err
            .with_as(|e: &cli::Error| (e.code.to_string(), e.hint.clone()))
            .unwrap();
        assert_eq!((&*code, hint.is_empty()), ("not_found", want.is_empty()));
        assert!(hint.contains(want), "{hint}");
    }
}

/// text.replace at "document" goes over the pages in order: it counts every
/// match, writes all or the one asked for, and lists each shape once.
#[test]
fn text_replace_in_the_document() {
    let two = |op: &str| {
        let ops = format!(
            r#"{{"op":"page.add","as":"p","name":"Two","to":"page0","position":"before"}},{{"op":"object.add","at":"$p","geom":"rect","box":[9,9,80,40],"html":"<p>zz A zz</p>"}},{{"op":"object.add","at":"page0","geom":"rect","box":[9,9,80,40],"html":"<p>zz B</p>"}},{op}"#
        );
        crate::refs_test::run_on(fixture("v5-glue"), &ops)
    };
    let texts = |op: &str| {
        let (res, _) = two(op).map_err(|err| err.to_string()).unwrap();
        let text = |b: &gostd::json::RawMessage| {
            let o = gostd::json::raw_object(b).unwrap();
            let get = |key: &str| o.get(key).map(|t| gostd::json::parse_string(t).unwrap());
            Some((get("id")?, get("text")?))
        };
        res.changed.iter().filter_map(text).collect::<Vec<_>>()
    };
    let pair = |a: &str, b: &str| {
        [("page1/s1", a), ("page0/s10", b)]
            .map(|(id, t)| (id.to_string(), t.to_string()))
            .to_vec()
    };
    let op = |more: &str| {
        format!(r#"{{"op":"text.replace","at":"document","select":"zz","with":"y"{more}}}"#)
    };
    assert_eq!(texts(&op(r#","all":true"#)), pair("y A y", "y B"));
    assert_eq!(texts(&op(r#","occurrence":3"#)), pair("zz A zz", "y B"));
    let err = two(&op("")).err().unwrap();
    let matches = err.with_as(|e: &cli::Error| (e.code.to_string(), e.matches));
    assert_eq!(matches, Some(("ambiguous".to_string(), 3)));
}

/// An object the plan moves over the page's edge is reported, and is not new
/// when it was over it before; one the plan leaves alone is only on a page whose size it changes.
#[test]
fn objects_that_cross_the_edge() {
    let found = |ops: &str| {
        let (res, _) = crate::refs_test::run_on(fixture("v5-glue"), ops)
            .map_err(|err| err.to_string())
            .unwrap();
        let of = |h: &plan::Hazard| (h.at.clone(), h.reason.clone(), h.new);
        let off = res.hazards.iter().filter(|h| h.kind == "off_page");
        off.map(of).collect::<Vec<_>>()
    };
    let add =
        |x: i32| format!(r#"{{"op":"object.add","at":"page0","geom":"rect","box":[{x},9,80,40]}}"#);
    let hazard = |reason: &str| [("page0/s10".to_string(), reason.to_string(), true)];
    assert_eq!(found(&add(0)), []);
    assert_eq!(found(&add(-9)), hazard("crosses_edge"));
    assert_eq!(found(&add(-90)), hazard("outside"));
    // A page that a plan makes narrower has every object over its new edge.
    let wide = |w: i32| format!(r#"{{"op":"page.set","at":"page0","size":[{w},792]}}"#);
    assert_eq!(found(&wide(600)), []);
    let crossing = found(&wide(150));
    let s1 = ("page0/s1".to_string(), "crosses_edge".to_string(), true);
    assert!(crossing.contains(&s1), "{crossing:?}");

    // One that was over the old edge too is not new.
    let over = br#"{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[-9,9,80,40]}]}"#;
    let d = fixture("v5-glue");
    let opt = Options {
        out: d.dir.file("over.vsdx"),
        ..Default::default()
    };
    run(&d.path, vsdx_ops::parse_plan(over).0.as_ref(), &opt).unwrap();
    let set = format!(r#"{{"ops":[{}]}}"#, wide(600));
    let again = Options {
        out: d.dir.file("out.vsdx"),
        ..Default::default()
    };
    let plan = vsdx_ops::parse_plan(set.as_bytes()).0;
    let res = run(&opt.out, plan.as_ref(), &again).unwrap();
    let off = res.hazards.iter().filter(|h| h.kind == "off_page");
    let off: Vec<_> = off.map(|h| (h.at.as_str(), h.new)).collect();
    assert_eq!(off, [("page0/s10", false)]);
}

/// Core properties that are not well formed stop no edit elsewhere and are
/// kept as they are; an operation on them is refused.
#[test]
fn unreadable_properties() {
    const PART: &str = "docProps/core.xml";
    let run_on = |op: &str| {
        let mut members = crate::testdrawing::members_of("v5-glue");
        let mut put = |name: &str, end: &str, more: &str| {
            let body = String::from_utf8(members[name].to_vec()).unwrap();
            assert!(body.contains(end));
            let body = body.replacen(end, &format!("{more}{end}"), 1);
            members.insert(name.into(), body.into());
        };
        let core = "application/vnd.openxmlformats-package.core-properties+xml";
        put(
            "[Content_Types].xml",
            "</Types>",
            &format!(r#"<Override PartName="/{PART}" ContentType="{core}"/>"#),
        );
        let core =
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
        put(
            "_rels/.rels",
            "</Relationships>",
            &format!(r#"<Relationship Id="rIdCore" Type="{core}" Target="{PART}"/>"#),
        );
        members.insert(PART.into(), "<a><b".to_string().into());
        crate::refs_test::run_on(crate::testdrawing::write(&members), op)
    };
    let (res, _) = run_on(r#"{"op":"object.move","at":"page0/s1","dx":9}"#)
        .map_err(|err| err.to_string())
        .unwrap();
    assert!(res.parts.contains(&"/visio/pages/page1.xml".to_string()));
    assert!(!res.parts.contains(&"/docprops/core.xml".to_string()));
    let err = run_on(r#"{"op":"document.set_properties","title":"T"}"#).err();
    let code = err.unwrap().with_as(|e: &cli::Error| e.code.to_string());
    assert_eq!(code.as_deref(), Some(cli::CODE_UNREADABLE_TARGET));
}
