//! The names of objects a plan adds without one.
use crate::deck_test::slides;
use crate::laws_slide_test::apply_fixed;
use crate::laws_test::{read_raw, text};

/// Each new object is named by what it is and its id less one; a name the
/// plan gives, empty or not, is kept.
#[test]
fn new_names() {
    let add = |more: &str| format!(r#"{{"op":"object.add","at":"slide1",{more}}}"#);
    let path = slides();
    let ops = [
        add(r#""kind":"shape","as":"a","geom":"round_rect","box":[0,0,9,9]"#),
        add(
            r#""kind":"shape","as":"b","geom":"rect","tx_box":true,"html":"<p>x</p>","box":[0,0,9,9]"#,
        ),
        add(r#""kind":"shape","path":"M 0 0 L 9 9","box":[0,0,9,9]"#),
        add(r#""kind":"connector","geom":"straight_connector1","from":[0,0],"to":[9,9]"#),
        add(r#""kind":"shape","geom":"rect","name":"","box":[0,0,9,9]"#),
        r#"{"op":"object.group","at":["$a","$b"]}"#.to_string(),
    ];
    apply_fixed(&path, &path, &ops).unwrap();
    let slide = read_raw(&path).unwrap().swap_remove(0);
    let list = slide.objects.iter();
    let mut named: Vec<(i64, String)> = list
        .map(|o| {
            (
                text(o, "id").rsplit_once("/s").unwrap().1.parse().unwrap(),
                text(o, "name"),
            )
        })
        .collect();
    named.sort_unstable();
    let new = &named[named.len() - ops.len()..];
    for ((id, name), what) in new.iter().zip([
        "Rectangle: Rounded Corners",
        "TextBox",
        "Freeform: Shape",
        "Straight Arrow Connector",
        "",
        "Group",
    ]) {
        let want = if what.is_empty() {
            String::new()
        } else {
            format!("{what} {}", id - 1)
        };
        assert_eq!(*name, want);
    }
}

/// A copy has the name the plan gives it, else the original's, which keeps
/// its own.
#[test]
fn names_of_copies() {
    let path = slides();
    let copy = |more: &str| format!(r#"{{"op":"object.duplicate","at":"slide1/s2"{more}}}"#);
    let ops = [copy(r#","dx":9,"name":"Second""#), copy("")];
    let names = || -> Vec<String> {
        let slide = read_raw(&path).unwrap().swap_remove(0);
        slide.objects.iter().map(|o| text(o, "name")).collect()
    };
    let old = names()[0].clone();
    apply_fixed(&path, &path, &ops).unwrap();
    assert_eq!(names()[..3], [old.clone(), old, "Second".into()]);
    let err = apply_fixed(&path, &path, &[copy(r#","name":"\u0001""#)]).unwrap_err();
    assert!(err.to_string().contains("ops[0].name"), "{err}");
}

/// The kind is checked before the fields that depend on it, and a plan that
/// asks for a table is told which operation makes one.
#[test]
fn kinds() {
    let path = slides();
    let fault = |op: &str| {
        let e = apply_fixed(&path, &path, &[op.to_string()]).unwrap_err();
        let found = e.find::<cli::Error>();
        let c = found.as_ref().and_then(|e| e.downcast_ref::<cli::Error>());
        let near: Vec<&str> = c.map_or(Vec::new(), |c| {
            c.suggestions.iter().map(|s| s.name.as_str()).collect()
        });
        format!("{e} ({}) {near:?}", c.map_or("", |c| c.hint.as_str()))
    };
    let add = |kind: &str| {
        fault(&format!(
            r#"{{"op":"object.add","at":"slide1","kind":"{kind}"}}"#
        ))
    };
    let list = "is not one of shape, connector, picture";
    let e = add("chart");
    assert!(e.contains(list) && e.contains("ops[0].kind"), "{e}");
    assert!(!e.contains("geom") && !e.contains("table"), "{e}");
    let table = "a table is made with table.add";
    let e = add("table");
    assert!(
        e.contains(list) && e.contains(table) && !e.contains("geom"),
        "{e}"
    );
    let e = fault(r#"{"op":"table.insert","at":"slide1"}"#);
    assert!(e.contains("table.add"), "{e}");
}
