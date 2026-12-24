//! The hazards of objects that leave the slide or cannot hold their text,
//! and the hint of a table without a box.
use crate::deck_test as decks;
use crate::laws_shape_text_test::run_ops;
use crate::*;

/// hazards_of applies the plan of ops to the deck at path and returns the
/// kind, reason and newness of the hazards at the object at.
fn hazards_of(path: &str, ops: &[String], at: &str) -> Vec<(String, String, bool)> {
    let opt = Options {
        dry_run: true,
        ..Options::default()
    };
    let res = run_ops(path, path, ops, &opt).unwrap().result;
    let of = res.hazards.into_iter().filter(|h| h.at == at);
    of.map(|h| (h.kind, h.reason, h.new)).collect()
}

/// row is a hazard as hazards_of returns it.
fn row(kind: &str, reason: &str, new: bool) -> (String, String, bool) {
    (kind.into(), reason.into(), new)
}

/// size is the slide size, in points, of the deck at path.
fn size(path: &str) -> (f64, f64) {
    let (_pkg, d) = pptx_model::open(path).unwrap();
    let emu = pptx_model::EMU_PER_POINT as f64;
    (d.w / emu, d.h / emu)
}

/// An object wholly off its slide is reported by read and by a plan; one
/// across an edge only by the plan that changed it; one along an edge, or
/// within half a point of it, not at all.
#[test]
fn objects_off_the_slide() {
    let path = decks::deck(&decks::many_shapes(1));
    let (w, h) = size(&path);
    let set = |b: [f64; 4]| {
        vec![format!(
            r#"{{"op":"object.set","at":"slide1/s2","box":{b:?}}}"#
        )]
    };
    for (b, reason) in [
        ([0.0, 0.0, w, h], None),
        ([-0.4, 0.0, w + 0.8, h], None),
        ([-1.0, 0.0, w, h], Some("crosses_edge")),
        ([w - 50.0, h - 50.0, 100.0, 50.0], Some("crosses_edge")),
        ([w, 0.0, 100.0, 50.0], Some("outside")),
        ([0.0, -60.0, 100.0, 50.0], Some("outside")),
    ] {
        let want: Vec<_> = reason
            .map(|r| row("off_page", r, true))
            .into_iter()
            .collect();
        assert_eq!(hazards_of(&path, &set(b), "slide1/s2"), want, "{b:?}");
        let dir = laws::TempDir::new();
        let dst = dir.file("out.pptx");
        run_ops(&path, &dst, &set(b), &Options::default()).unwrap();
        let (_pkg, d) = pptx_model::open(&dst).unwrap();
        let s = d.read_slide(&d.resolve_slide("slide1").unwrap()).unwrap();
        let read = s.hazards.borrow().iter().any(|h| h.kind == "off_page");
        assert_eq!(read, reason == Some("outside"), "{b:?}");
        // What the input had is not new.
        let name = vec![r#"{"op":"object.set","at":"slide1/s2","name":"N"}"#.to_string()];
        let had: Vec<_> = reason
            .map(|r| row("off_page", r, false))
            .into_iter()
            .collect();
        assert_eq!(hazards_of(&dst, &name, "slide1/s2"), had, "{b:?}");
    }
}

/// A table that column.insert widens past the slide's edge is reported, and
/// shown with its new box.
#[test]
fn inserted_columns_leave_the_slide() {
    let path = decks::deck(&decks::table_slide(2, 2));
    let insert = |n: usize| {
        vec![format!(
            r#"{{"op":"column.insert","at":"slide1/s3/column:2","position":"after","count":{n}}}"#
        )]
    };
    let found = hazards_of(&path, &insert(30), "slide1/s3");
    assert_eq!(found, [row("off_page", "crosses_edge", true)]);
    let opt = Options {
        dry_run: true,
        ..Options::default()
    };
    let res = run_ops(&path, &path, &insert(30), &opt).unwrap().result;
    assert_eq!(res.changed.len(), 1);
    assert!(res.changed[0].as_str().contains(r#""box":["#));
}

/// A box lower than its text is large, or narrower than a letter where the
/// text wraps, is reported; one that only wraps badly is not.
#[test]
fn boxes_too_small_for_text() {
    let path = decks::deck(&decks::many_shapes(1));
    let add = |b: &str, more: &str, html: &str| {
        vec![format!(
            r#"{{"op":"object.add","kind":"shape","geom":"rect","at":"slide1","as":"n","box":{b},"text_block":{{"insets":{{"left":2,"top":2,"right":2,"bottom":2}}{more}}},"html":"{html}"}}"#
        )]
    };
    let big = r#"<span style=\"font-size:20pt\">Hello</span>"#;
    let mixed = r#"<span style=\"font-size:20pt\">A</span><span style=\"font-size:8pt\">b</span>"#;
    for (b, more, html, found) in [
        ("[10,10,100,40]", "", big, false),
        ("[10,10,100,20]", "", big, true),
        ("[10,10,100,20]", "", mixed, false),
        ("[10,10,100,20]", r#","autofit":"shrink""#, big, false),
        ("[10,10,100,20]", r#","vert":"vert""#, big, false),
        ("[10,10,8,90]", "", big, true),
        ("[10,10,8,90]", r#","wrap":"none""#, big, false),
        ("[10,10,20,90]", "", big, false),
        ("[10,10,100,20]", "", "", false),
    ] {
        let opt = Options {
            dry_run: true,
            ..Options::default()
        };
        let res = run_ops(&path, &path, &add(b, more, html), &opt)
            .unwrap()
            .result;
        let kinds: Vec<_> = res.hazards.iter().map(|h| (&*h.kind, &*h.reason)).collect();
        let want: &[_] = if found {
            &[("text_overflow", "box")]
        } else {
            &[]
        };
        assert_eq!(kinds, want, "{b} {more} {html}");
    }
}

/// Column widths are shared out in proportion over the width of the box.
#[test]
fn column_widths_are_scaled() {
    let path = decks::deck(&decks::many_shapes(1));
    let add = r#"{"op":"table.add","at":"slide1","box":[10,10,300,40],"rows":1,"columns":3,"column_widths":[1,2,1]}"#;
    let opt = Options {
        dry_run: true,
        ..Options::default()
    };
    let res = run_ops(&path, &path, &[add.into()], &opt).unwrap().result;
    let entry = res.changed[0].as_str();
    assert!(entry.contains(r#""cols":[75,150,75]"#), "{entry}");
}

/// A new table without a box is told the slide's size, and where its
/// layout puts content.
#[test]
fn a_missing_box_is_hinted() {
    let path = decks::slides();
    let (w, h) = size(&path);
    let ops = [r#"{"op":"table.add","at":"slide1","rows":1,"columns":1}"#.to_string()];
    let err = run_ops(&path, &path, &ops, &Options::default())
        .err()
        .unwrap();
    let e = &cli::as_errors(&err)[0];
    assert_eq!(e.path, "ops[0].box");
    let want = format!("the slide's size is [{w}, {h}]");
    assert!(e.hint.starts_with(&want), "{}", e.hint);
}
