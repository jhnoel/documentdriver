//! The box laws on groups made by group.create and on their members, whose
//! cells are bound to the group's size.
use crate::laws_object_test::*;
use crate::laws_test::*;
use crate::testdrawing::{Drawing, blank};
use std::collections::HashSet;
use std::rc::Rc;
use vsdx_ops::GroupCreateSpec;

/// strings is list as owned strings.
fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// group is a group.create of members, as name.
pub(crate) fn group(name: &str, members: &[&str]) -> LawOp {
    Rc::new(GroupCreateSpec { at: strings(members), as_: name.into(), ..Default::default() })
}

/// drawn is the blank drawing with ops applied.
pub(crate) fn drawn(ops: &[LawOp]) -> Drawing {
    let d = blank();
    law_apply(&d.path, &d.path, ops).unwrap();
    d
}

/// groups is a drawing of two groups, one of them rotated and flipped.
fn groups() -> Drawing {
    drawn(&[
        add_shape("a", "rect", [72.0, 72.0, 100.0, 50.0]),
        add_shape("b", "ellipse", [200.0, 90.0, 60.0, 60.0]),
        group("g", &["$a", "$b"]),
        add_shape("c", "rect", [100.0, 300.0, 80.0, 40.0]),
        add_shape("d", "rect", [220.0, 340.0, 40.0, 90.0]),
        group("h", &["$c", "$d"]),
        set_op("$h", |s| (s.rot, s.flip_h) = (Some(30.0), Some(true))),
    ])
}

/// only is the box suite on the objects keep chooses.
fn only(keep: fn(&vsdx_model::Object) -> bool) -> LawSuite<BoxValue> {
    let mut s = box_suite();
    let read = s.read;
    s.read = Box::new(move |path| {
        let kept: HashSet<String> = law_pages(path)?.iter().flat_map(LawPage::objects).filter(|o| keep(o)).map(|o| o.id.clone()).collect();
        Ok(read(path)?.into_iter().filter(|(t, _)| kept.contains(&t.addr)).collect())
    });
    s
}

/// A member's first move replaces its group-size formulas with values, so
/// its undo pair restores what read shows but not the bytes.
#[test]
fn members_of_groups() {
    let mut s = only(|o| !o.parent.is_empty());
    s.sticky = Some(Box::new(|_, _| true));
    let r = exercised(s.check(&groups().path, 51));
    assert!(r.targets == 4 && r.undo_plans > 0 && r.inverse_refused == 0 && r.undo_refused == 0, "{r:?}");
}

/// Moving a group leaves its members' bytes alone.
#[test]
fn groups_themselves() {
    let r = exercised(only(|o| o.kind == vsdx_model::GROUP).check(&groups().path, 52));
    assert!(r.targets == 2 && r.undo_plans > 0, "{r:?}");
}
