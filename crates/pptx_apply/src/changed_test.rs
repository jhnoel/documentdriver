//! What an edit result's changed and deleted hold: each thing the plan made
//! or changed once, as read shows it afterwards.
use crate::deck_test::slides;
use crate::laws_shape_text_test::run_ops;
use crate::*;

/// ids applies the plan of ops, JSON objects, to the deck slides and returns
/// the ids in changed, by kind of entry, and deleted.
fn ids(ops: &[&str]) -> (Vec<String>, Vec<String>) {
    let src = slides();
    let ops: Vec<String> = ops.iter().map(|op| op.to_string()).collect();
    let ids = run_ops(
        &src,
        &src,
        &ops,
        &Options {
            changed_ids: true,
            dry_run: true,
            ..Options::default()
        },
    )
    .unwrap()
    .result;
    let changed = ids.changed.iter().map(|c| c.as_str().replace('"', ""));
    let full = run_ops(
        &src,
        &src,
        &ops,
        &Options {
            dry_run: true,
            ..Options::default()
        },
    )
    .unwrap()
    .result;
    let changed: Vec<String> = changed.collect();
    assert_eq!(full.changed.len(), changed.len());
    for (entry, id) in full.changed.iter().zip(&changed) {
        let start = format!(r#"{{"id":"{id}""#);
        assert!(entry.as_str().starts_with(&start), "{}", entry.as_str());
    }
    (changed, full.deleted)
}

/// A new slide is one entry, and an object on it one of its own when the
/// plan made it or changed it after the slide, not when it only came with
/// the slide. What the plan made and removed is in neither list.
#[test]
fn objects_of_new_slides() {
    let copy = r#"{"op":"slide.duplicate","at":"slide1","as":"c"}"#;
    let slide = |list: &[String]| -> Vec<String> {
        let new = |s: &&String| s.starts_with("slide5");
        list.iter().filter(new).cloned().collect()
    };
    let (changed, _) = ids(&[copy]);
    assert_eq!(slide(&changed), ["slide5"]);
    let title = r#"{"op":"text.set","at":"$c/s2","html":"New"}"#;
    let again = r#"{"op":"object.move","at":"$c/s2","dx":5,"dy":0}"#;
    let (changed, _) = ids(&[copy, title, again]);
    assert_eq!(slide(&changed), ["slide5", "slide5/s2"]);
    // An edit that changes nothing makes no entry.
    let still = r#"{"op":"object.move","at":"$c/s2","dx":0,"dy":0}"#;
    assert_eq!(slide(&ids(&[copy, still]).0), ["slide5"]);
    let add =
        r#"{"op":"object.add","at":"$c","as":"n","kind":"shape","geom":"rect","box":[1,2,3,4]}"#;
    let (changed, _) = ids(&[copy, add]);
    assert_eq!(slide(&changed).len(), 2, "{changed:?}");
    let gone = r#"{"op":"object.delete","at":"$n"}"#;
    let (changed, deleted) = ids(&[copy, add, gone]);
    assert_eq!(slide(&changed), ["slide5"]);
    assert!(deleted.is_empty(), "{deleted:?}");
    // A slide from a layout, with an object added to it.
    let new = r#"{"op":"slide.add","layout":"slideLayout1","as":"c"}"#;
    assert_eq!(slide(&ids(&[new]).0), ["slide5"]);
    assert_eq!(slide(&ids(&[new, add]).0).len(), 2);
    // A slide made and deleted leaves no trace.
    let gone = r#"{"op":"slide.delete","at":"$c"}"#;
    let (changed, deleted) = ids(&[copy, title, gone]);
    assert!(slide(&changed).is_empty() && deleted.is_empty());
}

/// Both lists are in document order, whatever order the plan works in: the
/// deck, then each slide before its objects.
#[test]
fn document_order() {
    let props = r#"{"op":"document.set_properties","title":"T"}"#;
    let last = r#"{"op":"object.move","at":"slide3/s2","dx":5,"dy":0}"#;
    let first = r#"{"op":"object.move","at":"slide1/s2","dx":5,"dy":0}"#;
    let copy = r#"{"op":"slide.duplicate","at":"slide1","as":"c"}"#;
    let title = r#"{"op":"text.set","at":"$c/s2","html":"New"}"#;
    let changed = ids(&[last, copy, title, first, props]).0;
    let place = |id: &str| changed.iter().position(|c| c == id).unwrap();
    let order = [
        "document",
        "slide1/s2",
        "slide5",
        "slide5/s2",
        "slide3",
        "slide3/s2",
    ];
    assert!(order.map(place).is_sorted(), "{changed:?}");
    let object = r#"{"op":"object.delete","at":"slide3/s2"}"#;
    let slide = r#"{"op":"slide.delete","at":"slide2"}"#;
    let other = r#"{"op":"object.delete","at":"slide1/s2"}"#;
    let deleted = ids(&[object, slide, other]).1;
    assert_eq!(deleted, ["slide1/s2", "slide2", "slide3/s2"]);
}

/// Deleted rows and columns are listed by their numbers in the input,
/// however the plan moved them, and one the plan inserted is not.
#[test]
fn deleted_table_lines() {
    let src = crate::deck_test::deck(&crate::deck_test::table_slide(3, 3));
    let run = |ops: &[&str]| {
        let ops: Vec<String> = ops.iter().map(|op| op.to_string()).collect();
        let opt = Options {
            dry_run: true,
            ..Options::default()
        };
        run_ops(&src, &src, &ops, &opt).unwrap().result.deleted
    };
    let insert = r#"{"op":"row.insert","at":"slide1/s3/row:1","position":"before"}"#;
    let first = r#"{"op":"row.delete","at":"slide1/s3/row:1"}"#;
    let second = r#"{"op":"row.delete","at":"slide1/s3/row:2"}"#;
    let column = r#"{"op":"column.delete","at":"slide1/s3/column:2"}"#;
    assert_eq!(
        run(&[second, column]),
        ["slide1/s3/row:2", "slide1/s3/column:2"]
    );
    assert!(run(&[insert, first]).is_empty());
    assert_eq!(run(&[insert, second]), ["slide1/s3/row:1"]);
}
