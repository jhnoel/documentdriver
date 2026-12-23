use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::Node;
use plan::Hazard;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use vsdx_edit::Workspace;
use vsdx_integrity::{Carried, ShapeRef};

/// copyPairs returns, for the page parts among parts, every Shape the
/// plan made as a copy (object.duplicate) that is still in the page,
/// mapped to the shape of the input it was copied from: the edit core's
/// provenance (SourceOf), followed through copies of copies to an
/// element the plan did not create. The gate budgets a copy's findings
/// by its source's in the input (ruling C17).
///
/// The source is taken to be in the copy's part: the core copies a
/// shape only within its page (edit.DuplicateShape), and a source a
/// later operation deleted is no longer in any tree to say otherwise.
/// A copy whose source is a shape the plan created fresh, or whose
/// source or own ID does not parse, is left out, so its findings are
/// judged as the tool's own.
pub(crate) fn copy_pairs(ws: &Workspace, parts: &[String]) -> Result<BTreeMap<ShapeRef, ShapeRef>> {
    let core = ws.core();
    let mut out = BTreeMap::new();
    for part in parts {
        if !is_page_part(&ws.package(), part) {
            continue;
        }
        let created = core
            .created_in(part)
            .map_err(|err| errorf!(wrap err; "apply: copies in {part}: {err}"))?;
        let key = opc::part_key(part);
        for top in created {
            top.walk(&mut |n| {
                if !is_shape(n) {
                    return true;
                }
                if let Some(src) = input_source(ws, n)
                    && let (Some(cid), Some(sid)) = (shape_id(n), shape_id(src))
                {
                    out.insert(
                        ShapeRef {
                            part: key.clone(),
                            id: cid,
                        },
                        ShapeRef {
                            part: key.clone(),
                            id: sid,
                        },
                    );
                }
                true
            });
        }
    }
    Ok(out)
}

/// Reports whether part is a page part the plan left in the drawing.
fn is_page_part(pkg: &Rc<opc::Package>, part: &str) -> bool {
    pkg.part(part)
        .and_then(|pt| pt.content_type())
        .is_ok_and(|ct| ct == ooxml_ctypes::CTMS_VISIO_PAGE)
}

/// Reports whether n is a Shape element.
fn is_shape(n: Node) -> bool {
    n.kind() == ooxml_tree::Kind::ElementNode
        && n.local() == vsdx_vsd::ELEM_SHAPE
        && vsdx_vsd::is_main(n.space())
}

/// inputSource returns the element of the input that n was copied from,
/// following copies of copies, or nil when n is not a copy or its chain
/// ends at an element the plan created fresh. The walk stops at a
/// repeated element, so a cycle (never recorded by the core) gives nil.
pub(crate) fn input_source(ws: &Workspace, n: Node) -> Option<Node> {
    let core = ws.core();
    let mut seen = HashSet::from([n]);
    let mut next = core.source_of(n);
    while let Some(s) = next {
        if !seen.insert(s) {
            return None;
        }
        if !core.created(s) {
            return Some(s);
        }
        next = core.source_of(s);
    }
    None
}

/// shapeID returns the ID attribute of Shape element n, or None when the
/// ID is absent or not a 32-bit unsigned number.
pub(crate) fn shape_id(n: Node) -> Option<u32> {
    let raw = n.attr("ID")?;
    gostd::strconv::parse_uint(&raw, 10, 32)
        .ok()
        .map(|id| id as u32)
}

/// carriedHazards returns the findings the input already had as defects.
/// One on a copy the plan made is at the copy's output address, new (the
/// output has an occurrence the input did not; ruling C21), its detail the
/// finding's ending with the input shape it was copied from.
pub(crate) fn carried_hazards(carried: &[Carried]) -> Vec<Hazard> {
    carried
        .iter()
        .map(|c| Hazard {
            kind: plan::DEFECT.into(),
            at: c.finding.at.clone(),
            new: !c.source.is_empty(),
            reason: vsdx_integrity::reason(&c.finding.kind).into(),
            detail: if c.source.is_empty() {
                c.finding.detail.clone()
            } else {
                c.finding.detail.clone() + &copied_from(&c.source)
            },
        })
        .collect()
}

/// copiedFrom returns the detail suffix of a hazard on a copy whose
/// source has the same kind in the input (ruling C21).
pub(crate) fn copied_from(source: &str) -> String {
    format!("; copied from {source}, which has it in the input")
}

/// copyOrigin is where a copy came from: the page address it and its
/// source are on, and the source's shape ID in the input.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CopyOrigin {
    pub(crate) page: String,
    pub(crate) source: u32,
}

/// copyOrigins returns, for each copy of copies (copyPairs), its output
/// address mapped to its origin. A copy on a part that is not a page of
/// the drawing is left out.
pub(crate) fn copy_origins(
    ws: &Workspace,
    copies: &BTreeMap<ShapeRef, ShapeRef>,
) -> BTreeMap<String, CopyOrigin> {
    let mut out = BTreeMap::new();
    if copies.is_empty() {
        return out;
    }
    let page_at = page_addrs(ws);
    for (c, s) in copies {
        let Some(page) = page_at.get(&c.part) else {
            continue;
        };
        out.insert(
            vsdx_vsd::shape_id(page, c.id, 1),
            CopyOrigin {
                page: page.clone(),
                source: s.id,
            },
        );
    }
    out
}

/// pageAddrs maps each page part of the drawing (by opc.PartKey) to the
/// page's address as read gives it: its ID, with ~n for the n-th page
/// sharing that ID.
pub(crate) fn page_addrs(ws: &Workspace) -> BTreeMap<String, String> {
    let doc = ws.doc();
    let mut page_at = BTreeMap::new();
    let mut counts: BTreeMap<u32, i64> = BTreeMap::new();
    for page in doc.pages.borrow().iter() {
        let count = counts.entry(page.id).or_default();
        *count += 1;
        if !page.part.is_empty() {
            page_at
                .entry(opc::part_key(&page.part))
                .or_insert_with(|| vsdx_vsd::page_id(page.id, *count));
        }
    }
    page_at
}

/// createdShapes returns the output address of every Shape the plan
/// made, fresh or as a copy, on the pages among parts (the edit core's
/// Made: an input shape moved into a group the plan made is not one), so
/// that plan.MarkNew marks every hazard on them new, even where a shape
/// the plan deleted had that kind at the same address (ruling C21). As
/// for copies, the address takes the shape's first occurrence of its ID
/// on the page; the plan gives a shape it makes an ID the page does not
/// hold.
pub(crate) fn created_shapes(ws: &Workspace, parts: &[String]) -> Result<BTreeMap<String, bool>> {
    let core = ws.core();
    let mut page_at = None;
    let mut out = BTreeMap::new();
    for part in parts {
        if !is_page_part(&ws.package(), part) {
            continue;
        }
        // The whole page, not only core.created_in: a shape made inside
        // an element the plan later removed (a copied group ungrouped)
        // is under no recorded element.
        let page_at = page_at.get_or_insert_with(|| page_addrs(ws));
        let Some(page) = page_at.get(&opc::part_key(part)) else {
            continue;
        };
        let doc = core
            .tree(part)
            .map_err(|err| errorf!(wrap err; "apply: shapes made in {part}: {err}"))?;
        let Some(root) = doc.root() else { continue };
        root.walk(&mut |n| {
            if n.kind() != ooxml_tree::Kind::ElementNode {
                return false;
            }
            if is_shape(n)
                && core.made(n)
                && let Some(id) = shape_id(n)
            {
                out.insert(vsdx_vsd::shape_id(page, id, 1), true);
            }
            true
        });
    }
    Ok(out)
}

/// markCopies applies ruling C21's detail to the read-model hazards of
/// the output: a hazard on a copy (origins, by output address) whose
/// source has the same kind in the input (input, as read shows it) ends
/// its detail by naming that source. Whether the hazard is new is
/// plan.MarkNew's, from the created shapes (createdShapes), copies
/// included: one rule.
pub(crate) fn mark_copies(
    hazards: &mut [Hazard],
    input: &[Hazard],
    origins: &BTreeMap<String, CopyOrigin>,
) {
    for h in hazards {
        let Some(o) = origins.get(&h.at) else {
            continue;
        };
        if let Some(src) = source_hazard(input, &h.kind, o) {
            h.detail += &copied_from(&src);
        }
    }
}

/// sourceHazard returns the address of the input hazard of kind on
/// o's source shape, or None when the source has no hazard of that kind.
pub(crate) fn source_hazard(input: &[Hazard], kind: &str, o: &CopyOrigin) -> Option<String> {
    let on_source = |h: &&Hazard| {
        h.kind == kind
            && vsdx_vsd::parse(&h.at).is_ok_and(|a| {
                a.kind == vsdx_vsd::KIND_SHAPE
                    && !a.in_master
                    && a.shape == o.source
                    && container_of(&a) == o.page
            })
    };
    input.iter().find(on_source).map(|h| h.at.clone())
}
