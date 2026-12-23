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
