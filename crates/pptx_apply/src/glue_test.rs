//! Glue: a connector's ends on the connection sites of shapes.
use crate::deck_test::slides;
use crate::laws_set_test::json;
use crate::laws_slide_test::apply_fixed;
use crate::laws_test::{RawObj, open_read, read_raw, text};

const A: &str = r##"{"op":"object.add","at":"slide1","as":"a","kind":"shape","name":"A","geom":"rect","box":[100,100,72,40]}"##;
const B: &str = r##"{"op":"object.add","at":"slide1","as":"b","kind":"shape","name":"B","geom":"rect","box":[300,100,72,40],"rot":90}"##;

/// line is object.add of a connector on slide1 with more fields.
fn line(more: &str) -> String {
    format!(
        r#"{{"op":"object.add","at":"slide1","kind":"connector","name":"L","geom":"straight_connector1",{more}}}"#
    )
}

/// last applies ops to the deck slides and returns the last object of slide1
/// and its hazards, or the error.
fn last(ops: &[&str]) -> Result<(RawObj, String), String> {
    let path = slides();
    let ops: Vec<String> = ops.iter().map(|op| op.to_string()).collect();
    apply_fixed(&path, &path, &ops).map_err(|e| {
        let found = e.find::<cli::Error>();
        let c = found.as_ref().and_then(|e| e.downcast_ref::<cli::Error>());
        format!("{e} (hint: {})", c.map_or("", |c| c.hint.as_str()))
    })?;
    let slide = read_raw(&path).unwrap().swap_remove(0);
    let o = slide.objects.last().unwrap().clone();
    let (_p, d) = open_read(&path).unwrap();
    let s = d.read_slide(&d.slides[0]).unwrap();
    let list = s.hazards.borrow();
    let own = list.iter().filter(|h| text(&o, "id").ends_with(&h.id));
    let hazards: Vec<String> = own.map(|h| h.detail.clone()).collect();
    Ok((o, hazards.join("; ")))
}

/// A connector glued at both ends needs no points: each end is at its site.
/// A side names the site nearest its middle as the shape stands on the
/// slide, so the top of a shape turned by 90 degrees is its left edge.
#[test]
fn sides() {
    let l = line(r#""from_glue":"$a:right","to_glue":"$b:top""#);
    let (o, hazards) = last(&[A, B, &l]).unwrap();
    let got = ["from", "to", "from_side", "to_side"].map(|k| json(&o, k));
    assert_eq!(got, ["[172,120]", "[336,84]", r#""right""#, r#""top""#]);
    assert!(json(&o, "from_glue").ends_with(":3\""), "{o:?}");
    assert!(json(&o, "to_glue").ends_with(":1\""), "{o:?}");
    assert_eq!(hazards, "");
    // The number the file holds, on the same site.
    let l = line(r#""from_glue":"$a:3","to_glue":"$b:1""#);
    let (o, _) = last(&[A, B, &l]).unwrap();
    assert_eq!(json(&o, "from"), "[172,120]");
    // One end glued, the other free; and a point given beside glue stays.
    let l = line(r#""from_glue":"$a:right","to":[200,200]"#);
    let (o, _) = last(&[A, &l]).unwrap();
    assert_eq!(
        [json(&o, "from"), json(&o, "to")],
        ["[172,120]", "[200,200]"]
    );
    let l = line(r#""from_glue":"$a:right","from":[180,120],"to":[200,200]"#);
    let (o, hazards) = last(&[A, &l]).unwrap();
    assert_eq!(json(&o, "from"), "[180,120]");
    assert!(hazards.contains("8 pt from"), "{hazards}");
}

/// An object is named by its full address too, on the connector's slide.
#[test]
fn addresses() {
    let l = line(r#""from_glue":"slide1/s2:bottom","to":[200,200]"#);
    let (o, _) = last(&[&l]).unwrap();
    assert_eq!(json(&o, "from_side"), r#""bottom""#);
    let add = r#"{"op":"slide.duplicate","at":"slide1","as":"s"}"#;
    let on = |at: &str, glue: &str| {
        format!(
            r#"{{"op":"object.add","at":"{at}","kind":"connector","name":"L","geom":"line","from_glue":"{glue}","to":[1,2]}}"#
        )
    };
    last(&[add, &on("$s", "$s/s2:top")]).unwrap();
    for (ops, want) in [
        (
            vec![on("slide1", "slide2/s2:top")],
            "slide2/s2 is on slide2; a connector is glued to an object of its own slide",
        ),
        (
            vec![add.into(), on("slide1", "$s/s2:top")],
            "a connector is glued to an object of its own slide",
        ),
        (
            vec![A.into(), on("slide2", "$a:top")],
            "$a is on slide1; a connector is glued to an object of its own slide",
        ),
        (
            vec![on("slide1", "$c:top")],
            "alias $c is not defined by an earlier operation's as",
        ),
        (
            vec![on("slide1", "s2:middle")],
            r#""middle" is not a site of s2: want its number, from 0, or its side: top, right, bottom or left"#,
        ),
        (
            vec![on("slide1", "none")],
            r#"missing field "from" (the end's point, [x, y]; not needed with from_glue)"#,
        ),
    ] {
        let ops: Vec<&str> = ops.iter().map(String::as_str).collect();
        let err = last(&ops).unwrap_err();
        assert!(err.contains(want), "{ops:?}: {err}");
    }
}

/// A site the shape lacks is refused with the sites it has; a shape whose
/// sites are not known takes a number, with the end's point.
#[test]
fn missing_sites() {
    let shape = |geom: &str| {
        format!(
            r#"{{"op":"object.add","at":"slide1","as":"a","kind":"shape","name":"A","geom":"{geom}","box":[0,0,80,40]}}"#
        )
    };
    let refused = |geom: &str, glue: &str, want: &str| {
        let err = last(&[&shape(geom), &line(glue)]).unwrap_err();
        assert!(err.contains(want), "{geom} {glue}: {err}");
    };
    let to = r#","to":[5,5]"#;
    refused(
        "rect",
        &format!(r#""from_glue":"$a:7"{to}"#),
        "has no connection site 7 (hint: it has 0 top, 1 left, 2 bottom, 3 right)",
    );
    let path = r#"{"op":"object.add","at":"slide1","as":"a","kind":"shape","name":"A","path":"M 0 0 L 9 9","box":[0,0,9,9]}"#;
    let err = last(&[path, &line(&format!(r#""from_glue":"$a:top"{to}"#))]).unwrap_err();
    let want = "has no connection site on its top (hint: it has no connection sites)";
    assert!(err.contains(want), "{err}");
}

/// Glue sent back as read shows it writes nothing, whatever it names.
#[test]
fn held_glue() {
    let l = line(r#""as":"l","from_glue":"$a:7","to":[5,5]"#);
    let a = &A.replace("rect", "ellipse");
    let geom = r#"{"op":"object.set","at":"$a","geom":"rect"}"#;
    let back = r#"{"op":"object.set","at":"$l","from_glue":"$a:7"}"#;
    let (o, _) = last(&[a, &l, geom, back]).unwrap();
    assert!(json(&o, "from_glue").ends_with(":7\""), "{o:?}");
    let other = r#"{"op":"object.set","at":"$l","from_glue":"$a:9"}"#;
    assert!(last(&[a, &l, geom, other]).is_err());
}
