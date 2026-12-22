//! The laws of connector ends that follow the shape they are glued to.
use crate::laws_group_test::*;
use crate::laws_object_test::*;
use crate::laws_test::*;
use crate::testdrawing::{Drawing, fixture};
use crate::*;
use laws::Target;
use ooxml_tree::Node;
use std::rc::Rc;
use vsdx_model::Object;
use vsdx_ops::{ObjectMoveSpec, Plan};

/// TOLERANCE is how far, in view points, a followed end may be from its
/// site: 1e-6 in.
const TOLERANCE: f64 = 72e-6;

/// FollowValue is a glue target's box, and the point-glued ends of other
/// connectors on it with whether each is on its site. member marks a group
/// member, whose first move replaces its formulas with values.
#[derive(Clone)]
struct FollowValue {
    rect: [f64; 4],
    ends: Vec<(String, bool)>,
    member: bool,
}

/// point_glue splits a point glue as read shows it ("s12:3") into the
/// target's stored ID and the point.
fn point_glue(glue: &str) -> Option<(u32, i64)> {
    let (head, point) = glue.split_once(':')?;
    Some((head.strip_prefix('s')?.parse().ok()?, point.parse().ok()?))
}

/// glued_to returns the ends point-glued to target among objects and the
/// stored IDs of their connectors.
fn glued_to(objects: &[Rc<Object>], target: &Object) -> (Vec<(String, bool)>, Vec<String>) {
    let (mut ends, mut connectors) = (Vec::new(), Vec::new());
    for o in objects {
        for (name, glue, end) in [("from", &o.from_glue, &o.from), ("to", &o.to_glue, &o.to)] {
            let (Some((id, n)), Some(end)) = (point_glue(&glue.borrow()), end.borrow().clone())
            else {
                continue;
            };
            if id == shape_id_of(&target.id) {
                let on = target
                    .sites
                    .borrow()
                    .iter()
                    .any(|s| s.n == n && (s.pt.x - end.x).hypot(s.pt.y - end.y) <= TOLERANCE);
                ends.push((format!("{} {name}", o.id), on));
                connectors.push(shape_id_of(&o.id).to_string());
            }
        }
    }
    (ends, connectors)
}

/// asks_nothing reports whether moving addr by 1 pt applies and leaves
/// nothing for Visio to recalculate: every glued end follows.
fn asks_nothing(path: &str, addr: &str) -> bool {
    let plan = Plan {
        ops: vec![Rc::new(ObjectMoveSpec {
            at: addr.into(),
            dx: 1.0,
            dy: 0.0,
        })],
        ..Default::default()
    };
    run(
        path,
        Some(&plan),
        &Options {
            dry_run: true,
            ..Default::default()
        },
    )
    .is_ok_and(|r| r.hazards.iter().all(|h| h.kind != "stale-values"))
}

/// follow_targets are the shapes and groups of lp with point-glued ends on
/// them (or on a group's children) that all follow, each with its
/// connectors' IDs after "#" in its address.
fn follow_targets(path: &str, lp: &LawPage) -> Vec<(Target, FollowValue)> {
    let mut out = Vec::new();
    let (objects, twice) = (lp.objects(), lp.duplicate_ids());
    for o in objects
        .iter()
        .filter(|o| !lp.scaled && boxed(o) && !twice.contains(&shape_id_of(&o.id)))
    {
        let Some(rect) = rect_of(o) else { continue };
        let (mut ends, mut connectors) = glued_to(&objects, o);
        for child in objects
            .iter()
            .filter(|c| c.parent == o.id && o.kind == vsdx_model::GROUP)
        {
            let (e, c) = glued_to(&objects, child);
            ends.extend(e);
            connectors.extend(c);
        }
        if !ends.is_empty() && asks_nothing(path, &o.id) {
            out.push((
                lp.at(&format!("{}#{}", o.id, connectors.join(","))),
                FollowValue {
                    rect,
                    ends,
                    member: !o.parent.is_empty(),
                },
            ));
        }
    }
    out
}

/// owns_followers reports whether e is the target's Shape or that of a
/// connector its address names. The Connects is never owned: following
/// keeps every row.
fn owns_followers(t: &Target, e: Node) -> bool {
    let ids = t
        .addr
        .split_once('#')
        .map(|(_, ids)| ids)
        .unwrap_or_default();
    owns_shape(t, e)
        || e.local() == vsdx_vsd::ELEM_SHAPE
            && ids
                .split(',')
                .any(|id| !id.is_empty() && id == attr(e, "ID"))
}

/// follow_suite: object.set box moves the target and every end must read
/// back on its site; moving there and back restores the bytes, the
/// followed ends included.
fn follow_suite() -> LawSuite<FollowValue> {
    let mut s = suite(
        "glue-follow",
        |_| Vec::new(),
        |v: &FollowValue| format!("{} {:?}", show_box(&v.rect), v.ends),
        |t, v| set_op(&shape_addr(&t.addr), |s| s.box_ = Some(v.rect.to_vec())),
        |rng, _, cur| {
            let mut v = cur.clone();
            nudge(rng, &mut v.rect);
            v.ends.iter_mut().for_each(|e| e.1 = true);
            v
        },
    );
    s.read = Box::new(|path| {
        Ok(law_pages(path)?
            .iter()
            .flat_map(|lp| follow_targets(path, lp))
            .collect())
    });
    s.units = Rc::new(GlueUnits);
    s.owns = Box::new(owns_followers);
    s.undo = Some(Box::new(move_pair));
    s.sticky = Some(Box::new(|_, v| v.member));
    s
}

/// grouped is a drawing with a group of two rectangles and, outside it, a
/// third one and two connectors glued to the group's children.
fn grouped() -> Drawing {
    let connector = |from: &str, to: &str| {
        add_op(|s| (s.kind, s.from_glue, s.to_glue) = ("connector".into(), from.into(), to.into()))
    };
    drawn(&[
        add_shape("p", "rect", [144.0, 72.0, 72.0, 36.0]),
        add_shape("q", "rect", [144.0, 216.0, 72.0, 36.0]),
        add_shape("r", "rect", [360.0, 144.0, 72.0, 36.0]),
        connector("$p:2", "$r:4"),
        connector("$r:3", "$q:2"),
        group("", &["$p", "$q"]),
    ])
}

#[test]
fn ends_follow_their_shape() {
    for d in [fixture("v5-glue"), grouped()] {
        let r = exercised(follow_suite().check(&d.path, 41));
        assert!(r.undo_plans > 0, "{r:?}");
    }
}
