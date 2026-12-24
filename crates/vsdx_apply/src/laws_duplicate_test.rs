//! The law suite of object.duplicate.
use crate::laws_test::*;
use laws::Target;
use ooxml_tree::{Kind, Node};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use vsdx_ops::{ObjectDeleteSpec, ObjectDuplicateSpec, ObjectMoveSpec};

/// DupValue is the number of objects in the target's container, and, for a
/// value to set, how far away to put a copy; without that, setting it is a
/// move by nothing.
#[derive(Clone)]
pub(crate) struct DupValue {
    count: usize,
    copy: Option<(f64, f64)>,
}

/// DupUnits divides a page part into the Shape elements the source already
/// had (IDs up to max_id), the Shapes of the page and of each of those,
/// and the Connects. A copy's shapes and rows are not units, so the units
/// of the source and the output pair up, and the copy shows in the bytes
/// of the container that holds it.
struct DupUnits {
    max_id: u32,
}

impl DupUnits {
    /// old reports whether e is a Shape the source already had.
    fn old(&self, e: Node) -> bool {
        e.local() == vsdx_vsd::ELEM_SHAPE
            && attr(e, "ID")
                .parse::<u32>()
                .is_ok_and(|id| id <= self.max_id)
    }
}

impl plan::Units for DupUnits {
    fn describe(&self, e: Node) -> String {
        GlueUnits.describe(e)
    }

    fn has_units(&self, doc: ooxml_tree::Document) -> bool {
        GlueUnits.has_units(doc)
    }

    fn is_unit(&self, e: Node) -> bool {
        GlueUnits.is_unit(e)
            && match e.local() {
                vsdx_vsd::ELEM_SHAPE => self.old(e),
                vsdx_vsd::ELEM_SHAPES => e.parent().is_some_and(|p| {
                    p.kind() == Kind::ElementNode
                        && (p.local() != vsdx_vsd::ELEM_SHAPE || self.old(p))
                }),
                _ => true,
            }
    }
}

/// owns_copy reports whether unit e takes part of a copy of t: the Shapes
/// that holds t, and the Connects.
fn owns_copy(t: &Target, e: Node) -> bool {
    e.kind() == Kind::ElementNode
        && (e.local() == vsdx_vsd::ELEM_CONNECTS
            || e.local() == vsdx_vsd::ELEM_SHAPES && e.elements_seq().any(|c| owns_shape(t, c)))
}

/// duplicate_suite is the suite for the drawing at src: every object of
/// the pages whose largest shape ID is the drawing's largest, so that a
/// copy's IDs are above every one the source holds. invalid_output is a
/// documented refusal when the source already has a finding of its kind: a
/// copy does not carry its source's defects.
pub(crate) fn duplicate_suite(src: &str) -> LawSuite<DupValue> {
    let largest = |lp: &LawPage| {
        lp.objects()
            .iter()
            .map(|o| shape_id_of(&o.id))
            .max()
            .unwrap_or_default()
    };
    // A stencil has no pages and v10 parts that do not open.
    let page_max: HashMap<String, u32> = law_pages(src)
        .unwrap_or_default()
        .iter()
        .map(|lp| (lp.id(), largest(lp)))
        .collect();
    let max_id = page_max.values().copied().max().unwrap_or_default();
    let findings = opc::open(src)
        .and_then(|p| vsdx_integrity::check(Some(&p)))
        .unwrap_or_default();
    let kinds: HashSet<String> = findings.into_iter().map(|f| f.kind).collect();
    let read = move |lp: &LawPage| {
        if max_id == 0 || page_max.get(&lp.id()) != Some(&max_id) {
            return Vec::new();
        }
        let objects = lp.objects();
        let count = |parent: &str| objects.iter().filter(|o| o.parent == parent).count();
        objects
            .iter()
            .map(|o| {
                (
                    lp.target(o),
                    DupValue {
                        count: count(&o.parent),
                        copy: None,
                    },
                )
            })
            .collect()
    };
    let set = |t: &Target, v: &DupValue| -> LawOp {
        match v.copy {
            None => Rc::new(ObjectMoveSpec {
                at: t.addr.clone(),
                ..Default::default()
            }),
            Some((dx, dy)) => Rc::new(ObjectDuplicateSpec {
                at: t.addr.clone(),
                name: None,
                dx,
                dy,
                ..Default::default()
            }),
        }
    };
    let mut s = suite(
        "duplicate",
        read,
        |v| v.count.to_string(),
        set,
        |rng, _, cur| {
            let [dx, dy] = [(); 2].map(|()| (9 * rng.int_n(4)) as f64);
            DupValue {
                count: cur.count + 1,
                copy: Some((dx, dy)),
            }
        },
    );
    s.refused = Box::new(move |err| {
        let defect = err.with_as::<cli::Error, _>(|e| {
            e.code == cli::CODE_INVALID_OUTPUT
                && e.detail
                    .split(' ')
                    .next()
                    .is_some_and(|k| kinds.contains(k))
        });
        law_refused(err) || defect.unwrap_or(false)
    });
    s.units = Rc::new(DupUnits { max_id });
    s.owns = Box::new(owns_copy);
    s.undo = Some(Box::new(|rng, t| {
        let copy = ObjectDuplicateSpec {
            name: None,
            at: t.addr.clone(),
            as_: "lawcopy".into(),
            dx: (9 * (1 + rng.int_n(3))) as f64,
            dy: 0.0,
        };
        (
            Rc::new(copy),
            Rc::new(ObjectDeleteSpec {
                at: "$lawcopy".into(),
            }),
        )
    }));
    s.budget = 4;
    s
}
