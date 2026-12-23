use crate::*;
use std::collections::{HashMap, HashSet};

/// ShapeRef names a shape by its part and its ID: the key that pairs a
/// copy with its source across the input and the output, whose page
/// addresses come from different readings of the drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShapeRef {
    pub part: String,
    pub id: u32,
}

/// Carried is a finding of the output that is the input's defect (contract
/// §10), not one the tool introduced: one the input has too, with no
/// source, or one on a shape the plan made as a copy that the copy's source
/// held in the input, whose address as the input's finding gives it is
/// source.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Carried {
    pub finding: Finding,
    pub source: String,
}

/// Gate sorts the findings of output on the changed parts against the
/// findings of input. copies maps each shape the plan made as a copy to
/// the input shape it came from (copies of copies already followed to
/// the input). A finding of a copy is carried when the copy holds that
/// kind no more often than its source held it in the input; otherwise
/// every finding of that kind on the copy is introduced. Any other
/// finding is introduced unless input has it exactly (kind, part,
/// address and detail): then it is carried, with no source. Findings on parts the plan did not change are
/// neither.
pub fn gate(
    input: &[Finding],
    output: &[Finding],
    changed: &[String],
    copies: &std::collections::BTreeMap<ShapeRef, ShapeRef>,
) -> (Vec<Finding>, Vec<Carried>) {
    let in_changed: HashSet<String> = changed.iter().map(|part| opc::part_key(part)).collect();
    let known: HashSet<&Finding> = input.iter().collect();
    // How often the source holds each kind, and where first.
    let mut budget: HashMap<KindAt, (i64, &str)> = HashMap::new();
    for f in input {
        if let Some(shape) = shape_ref(f) {
            let k = KindAt {
                kind: f.kind.clone(),
                shape,
            };
            budget.entry(k).or_insert((0, &f.at)).0 += 1;
        }
    }
    let mut held: HashMap<KindAt, i64> = HashMap::new();
    // The findings on changed parts, each with its place on a copy and
    // that copy's source.
    let mut judged = Vec::new();
    for f in output {
        if !in_changed.contains(&opc::part_key(&f.part)) {
            continue;
        }
        let copy = shape_ref(f).and_then(|shape| {
            let src = copies.get(&shape)?.clone();
            Some((
                KindAt {
                    kind: f.kind.clone(),
                    shape,
                },
                KindAt {
                    kind: f.kind.clone(),
                    shape: src,
                },
            ))
        });
        if let Some((k, _)) = &copy {
            *held.entry(k.clone()).or_default() += 1;
        }
        judged.push((f, copy));
    }
    let (mut introduced, mut carried) = (Vec::new(), Vec::new());
    for (f, copy) in judged {
        let Some((k, sk)) = copy else {
            if known.contains(f) {
                carried.push(Carried {
                    finding: f.clone(),
                    source: String::new(),
                });
            } else {
                introduced.push(f.clone());
            }
            continue;
        };
        let (allowed, source) = budget.get(&sk).copied().unwrap_or((0, ""));
        if held.get(&k).copied().unwrap_or(0) > allowed {
            introduced.push(f.clone());
            continue;
        }
        carried.push(Carried {
            finding: f.clone(),
            source: source.to_string(),
        });
    }
    (introduced, carried)
}

/// kindAt keys a finding kind on one shape.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct KindAt {
    pub(crate) kind: String,
    pub(crate) shape: ShapeRef,
}

/// shapeRef returns the shape finding f is located at, by part key and
/// ID, or false when its address is not a page shape's.
pub(crate) fn shape_ref(f: &Finding) -> Option<ShapeRef> {
    let a = vsdx_vsd::parse(&f.at).ok()?;
    if a.kind != vsdx_vsd::KIND_SHAPE || a.in_master {
        return None;
    }
    Some(ShapeRef {
        part: opc::part_key(&f.part),
        id: a.shape,
    })
}
