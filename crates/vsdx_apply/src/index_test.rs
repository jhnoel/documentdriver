//! The shape index against a walk of the page: random plans that add,
//! copy, move, reorder, group, ungroup and delete shapes, on pages with
//! groups, repeated IDs, masters and deleted shapes. Debug builds compare
//! the two after every operation (Workspace::index_fault) and at every
//! lookup (Workspace::shape_in, add_locate), so a plan that runs has
//! passed; the test sees to it that enough of them do.
use crate::laws_test::*;
use crate::testdrawing::*;
use gostd::rand::Rand;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_ops::*;

/// PLANS is how many plans run on each drawing, OPS how many operations
/// are tried in each.
const PLANS: u64 = 6;
const OPS: i64 = 14;

/// a_shape names a shape: one the plan made, or one the page may hold.
fn a_shape(rnd: &mut Rand, page: &str, ids: &[u32], made: &[String]) -> String {
    if !made.is_empty() && rnd.int_n(3) == 0 {
        return format!("${}", made[rnd.int_n(made.len() as i64) as usize]);
    }
    let id = ids[rnd.int_n(ids.len() as i64) as usize];
    vsdx_vsd::shape_id(page, id, if rnd.int_n(4) == 0 { 2 } else { 1 })
}

/// an_op is a random operation, the k-th of its plan, and its name.
fn an_op(
    rnd: &mut Rand,
    k: i64,
    page: &str,
    ids: &[u32],
    made: &[String],
) -> (&'static str, LawOp) {
    let at = a_shape(rnd, page, ids, made);
    let as_ = format!("n{k}");
    match rnd.int_n(11) {
        0 => (
            "object.add",
            add_op(|s| {
                (s.at, s.as_, s.geom, s.box_, s.html) = (
                    page.into(),
                    as_,
                    "rect".into(),
                    Some(vec![k as f64, 2.0, 30.0, 20.0]),
                    Some(format!("<p>New {k}</p>")),
                )
            }),
        ),
        1 => (
            "object.add in a group",
            add_op(|s| {
                (s.at, s.as_, s.geom, s.box_) = (
                    at,
                    as_,
                    "ellipse".into(),
                    Some(vec![5.0, k as f64, 12.0, 9.0]),
                )
            }),
        ),
        2 => ("object.delete", Rc::new(ObjectDeleteSpec { at })),
        3 => (
            "object.reorder",
            Rc::new(ObjectReorderSpec {
                at,
                to: if rnd.int_n(2) == 0 { "front" } else { "back" }.into(),
                ..Default::default()
            }),
        ),
        4 => {
            let to = a_shape(rnd, page, ids, made);
            (
                "object.reorder to a shape",
                Rc::new(ObjectReorderSpec {
                    at,
                    to,
                    position: "before".into(),
                }),
            )
        }
        5 => (
            "object.duplicate",
            Rc::new(ObjectDuplicateSpec {
                at,
                as_,
                name: None,
                dx: 4.0,
                dy: 3.0,
            }),
        ),
        6 => {
            let at = vec![at, a_shape(rnd, page, ids, made)];
            (
                "object.group",
                Rc::new(ObjectGroupSpec {
                    at,
                    as_,
                    ..Default::default()
                }),
            )
        }
        7 => ("object.ungroup", Rc::new(ObjectUngroupSpec { at })),
        8 => (
            "object.move",
            Rc::new(ObjectMoveSpec {
                at,
                dx: 2.0,
                dy: k as f64,
            }),
        ),
        9 => (
            "text.set",
            Rc::new(TextSetSpec {
                at,
                html: format!("<p>Set {k}</p>"),
                ..Default::default()
            }),
        ),
        _ => (
            "object.set",
            set_op(&at, |s| s.box_ = Some(vec![k as f64, 7.0, 25.0, 15.0])),
        ),
    }
}

#[test]
fn index_is_the_walk() {
    const PAGE1: &str = "visio/pages/page1.xml";
    let drawings = [
        ("groups", fixture("v4-groups")),
        (
            "groups that share IDs",
            patched(
                "v4-groups",
                &[
                    (PAGE1, "<Shape ID='21'", "<Shape ID='11'"),
                    (PAGE1, "<Shape ID='12'", "<Shape ID='20'"),
                ],
            ),
        ),
        (
            "a deleted shape in a group",
            patched(
                "v4-groups",
                &[(PAGE1, "<Shape ID='13'", "<Shape ID='13' Del='1'")],
            ),
        ),
        (
            "a shape with no readable ID",
            patched("v4-groups", &[(PAGE1, "<Shape ID='12'", "<Shape ID='x'")]),
        ),
        ("a master", fixture("v2-master")),
        ("glue", fixture("v5-glue")),
        ("defects", fixture("v10-defects")),
    ];
    let mut ran: BTreeMap<&str, usize> = BTreeMap::new();
    for (d, (what, drawing)) in drawings.iter().enumerate() {
        let pages = law_pages(&drawing.path).unwrap();
        let page = pages[0].id();
        let mut ids: Vec<u32> = pages[0]
            .objects()
            .iter()
            .map(|o| shape_id_of(&o.id))
            .collect();
        ids.push(13);
        for seed in 0..PLANS {
            let mut rnd = Rand::new_pcg(d as u64, seed);
            let (mut ops, mut made): (Vec<LawOp>, Vec<String>) = Default::default();
            for k in 0..OPS {
                let (name, op) = an_op(&mut rnd, k, &page, &ids, &made);
                ops.push(op);
                // A refused operation is left out; the rest still runs.
                if let Err(e) = law_apply(&drawing.path, &drawing.dir.file("out.vsdx"), &ops) {
                    assert!(
                        law_refused(&e) || e.to_string().contains("not_found"),
                        "{what}, plan {seed}, {name}: {e}"
                    );
                    ops.pop();
                    continue;
                }
                *ran.entry(name).or_default() += 1;
                if [
                    "object.add",
                    "object.add in a group",
                    "object.duplicate",
                    "object.group",
                ]
                .contains(&name)
                {
                    made.push(format!("n{k}"));
                }
            }
        }
    }
    println!("operations that ran: {ran:?}");
    assert!(
        ran.len() == 11 && ran.values().all(|&n| n >= 3),
        "too few operations ran: {ran:?}"
    );
}
