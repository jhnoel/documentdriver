use crate::*;
use geom::{GeomBox, Pt};
use gostd::math::hypot;
use ooxml_tree::Node;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use vsdx_inherit::{Resolver, Shape};

/// placed is what the walk keeps of each shape for the glue pass: its
/// object, the frame it sits in, and the effective master it carries
/// for a later re-index. It keeps no indexed sheet: the walk releases
/// each shape's sheet once its object is built, and the glue pass
/// indexes on demand only the shapes a Connect names.
pub(crate) struct Placed {
    pub(crate) obj: Rc<Object>,
    pub(crate) frame: vsdx_place::Frame,
    pub(crate) master: u32,
    pub(crate) has_master: bool,
    /// the connection sites a Connect glues to, by number, derived while
    /// the shape's sheet is indexed (None when the shape has no such site)
    pub(crate) glued: BTreeMap<i64, Option<Pt>>,
}

/// glue_sites collects the site numbers the Connects element glues to, by
/// the id of their shape.
pub(crate) fn glue_sites(connects: Option<Node>) -> HashMap<u32, BTreeSet<i64>> {
    let mut out: HashMap<u32, BTreeSet<i64>> = HashMap::new();
    for c in connects
        .into_iter()
        .flat_map(Node::elements_seq)
        .filter(|c| c.local() == vsdx_vsd::ELEM_CONNECT)
    {
        let cr = read_connect(c);
        if let Some(n) = site_number(&cr.to_cell) {
            out.entry(cr.to_id).or_default().insert(n);
        }
    }
    out
}

/// linker carries one linkConnects pass: the resolver, the
/// page height, memo, which holds a re-indexed sheet per named shape,
/// each indexed at most once for the pass, and left, which counts how
/// many remaining Connect rows still name a shape, so a memoised sheet is
/// released as soon as its last use is done.
pub(crate) struct Linker<'a> {
    pub(crate) r: &'a Resolver,
    pub(crate) page_h: f64,
    pub(crate) memo: HashMap<u32, Rc<Shape>>,
    pub(crate) left: HashMap<u32, usize>,
}

impl Linker<'_> {
    /// release drops the memoised sheet of id once its last naming
    /// Connect row has been handled, so the pass holds only the sheets
    /// of shapes still to come.
    pub(crate) fn release(&mut self, id: u32) {
        let left = self.left.entry(id).or_default();
        if *left > 0 {
            *left -= 1;
        }
        if *left == 0 {
            self.memo.remove(&id);
        }
    }
}

/// countNames counts, for every Connect row of connects, how often a
/// stored shape ID is named as FromSheet or ToSheet: the release
/// schedule of one linkConnects pass.
pub(crate) fn count_names(connects: Node) -> HashMap<u32, usize> {
    let mut left = HashMap::new();
    for c in connects.elements_seq() {
        if c.local() != vsdx_vsd::ELEM_CONNECT {
            continue;
        }
        for (name, value) in c.attrs_seq() {
            if (name == "FromSheet" || name == "ToSheet")
                && let Some(u) = parse_id(&value)
                && u != 0
            {
                *left.entry(u).or_default() += 1;
            }
        }
    }
    left
}

impl Linker<'_> {
    /// shapeOf returns the resolver shape of pl, indexing its node on
    /// first use and memoising it for the pass: a shape with no node has no sheet. Each shape is indexed at most
    /// once per pass.
    pub(crate) fn shape_of(&mut self, id: u32, pl: &Placed) -> Option<Rc<Shape>> {
        if let Some(s) = self.memo.get(&id) {
            return Some(s.clone());
        }
        let s = index_shape(pl.obj.node.get()?, pl.master, pl.has_master);
        self.memo.insert(id, s.clone());
        Some(s)
    }
}

/// linkConnects reads the page's Connects element (nil when none) into
/// p.Connections, each connector's FromGlue and ToGlue, and each other
/// shape's Glued (non-end FromCells), and adds the hazards:
/// dangling_glue for a Connect naming a missing shape, stale_connector
/// for a glued end farther than place.GlueTolerance (math.Hypot in view
/// points) from its site (point glue) or outside its target's box
/// (whole-shape glue). A Connect naming no FromSheet is a note. Chunk MF2.
pub(crate) fn link_connects(
    p: &Page,
    r: &Resolver,
    connects: Option<Node>,
    by_id: &HashMap<u32, Placed>,
    page_h: f64,
) {
    let Some(connects) = connects else {
        return;
    };
    let mut l = Linker {
        r,
        page_h,
        memo: HashMap::new(),
        left: count_names(connects),
    };
    let mut index: HashMap<u32, usize> = HashMap::new();
    for c in connects.elements_seq() {
        if c.local() != vsdx_vsd::ELEM_CONNECT || glued_of(p, c, by_id) {
            continue;
        }
        let cr = read_connect(c);
        let begin = cr.from_cell == vsdx_vsd::FROM_CELL_BEGIN;
        if !begin && cr.from_cell != vsdx_vsd::FROM_CELL_END {
            continue;
        }
        let from = by_id
            .get(&cr.from_id)
            .filter(|_| cr.from_ok && cr.from_id != 0);
        let Some(from) = from else {
            no_shape_note(p);
            continue;
        };
        let to = by_id.get(&cr.to_id);
        let glue = vsdx_vsd::glue(cr.to_id, &cr.to_cell, to.is_some());
        let (which, glue_name) = if begin {
            ("from", "from_glue")
        } else {
            ("to", "to_glue")
        };
        let at = {
            let mut conns = p.connections.borrow_mut();
            let at = *index.entry(cr.from_id).or_insert_with(|| {
                conns.push(Connection {
                    connector: from.obj.id.clone(),
                    ..Connection::default()
                });
                conns.len() - 1
            });
            let conn = &mut conns[at];
            let (obj_glue, conn_glue, conn_end) = if begin {
                (&from.obj.from_glue, &mut conn.from_glue, &mut conn.from)
            } else {
                (&from.obj.to_glue, &mut conn.to_glue, &mut conn.to)
            };
            obj_glue.replace(glue.clone());
            conn_glue.clone_from(&glue);
            if let Some(to) = to {
                conn_end.clone_from(&to.obj.id);
            }
            at
        };
        let Some(to) = to else {
            p.hazards.borrow_mut().push(Hazard {
                kind: "dangling_glue".into(),
                at: from.obj.id.clone(),
                detail: format!(
                    "{glue_name} names shape {}, which is not on the page",
                    cr.to_id
                ),
                ..Hazard::default()
            });
            continue;
        };
        let stale = l.stale(&cr, from, begin, to);
        p.connections.borrow_mut()[at].at_glue[usize::from(!begin)] =
            stale.as_ref().map(Option::is_none);
        if let Some((reason, detail)) = stale.flatten() {
            p.hazards.borrow_mut().push(Hazard {
                kind: "stale_connector".into(),
                at: from.obj.id.clone(),
                reason: reason.into(),
                detail: format!("{which} end is {detail} {glue}"),
            });
        }
        let side = if begin {
            &from.obj.from_side
        } else {
            &from.obj.to_side
        };
        side.set(l.side(&cr, to));
        l.release(cr.from_id);
        l.release(cr.to_id);
    }
}

/// SideOf returns the side of o's box that pt, one of its connection
/// sites, is on, as a plan names it ("s12:top"), "" for none. A 1-D shape
/// has none.
pub fn side_of(o: &Object, pt: Pt) -> &'static str {
    let one_d = o.kind == CONNECTOR || o.from.borrow().is_some() || o.to.borrow().is_some();
    let b = o.box_.borrow().as_deref().copied();
    b.filter(|_| !one_d)
        .and_then(|b| vsdx_place::side(&b, pt))
        .map_or("", |(side, _)| side)
}

impl Linker<'_> {
    /// side returns the side of the target's box that the site of row cr is
    /// on, "" for glue to another cell and a site that cannot be derived.
    fn side(&mut self, cr: &ConnectRow, to: &Placed) -> &'static str {
        site_number(&cr.to_cell)
            .and_then(|n| self.site_point(cr.to_id, to, n))
            .map_or("", |site| side_of(&to.obj, site))
    }

    /// stale returns the reason and the detail of a stale_connector hazard
    /// (off_site, "3 pt from site"; whole_shape_glue, "3 pt outside shape") on the connector from of row cr
    /// when its begin (begin true, which "from") or end (which "to") is
    /// farther than place.GlueTolerance from its point-glue site or outside
    /// its whole-shape target's box. An end or site that cannot be derived
    /// gives None: staleness is unknown, not false. Some(None) is an end
    /// that is where its glue puts it. The end, the
    /// target's box and its sites are read from the objects the walk
    /// already derived (From, To, Box, Sites, computed from the same
    /// cells in the same frame); only when a value was not derived there
    /// is the shape re-indexed on demand (shapeOf) and recomputed as
    /// before, so a shape a Connect names is indexed only when the
    /// staleness check truly needs it.
    pub(crate) fn stale(
        &mut self,
        cr: &ConnectRow,
        from: &Placed,
        begin: bool,
        to: &Placed,
    ) -> Option<Option<(&'static str, String)>> {
        let end = self.end_of(cr.from_id, from, begin)?;
        if cr.to_cell == vsdx_vsd::TO_CELL_PIN {
            let b = self.box_of(cr.to_id, to)?;
            let local = b.matrix().invert()?.apply(end);
            let outside = |v: f64, size: f64| {
                if v < 0.0 {
                    -v
                } else if v > size {
                    v - size
                } else {
                    0.0
                }
            };
            let d = hypot(outside(local.x, b.w), outside(local.y, b.h));
            return Some((d > vsdx_place::GLUE_TOLERANCE).then(|| {
                (
                    "whole_shape_glue",
                    format!("{} pt outside shape", geom::format_num(d)),
                )
            }));
        }
        let site = self.site_point(cr.to_id, to, site_number(&cr.to_cell)?)?;
        let d = hypot(end.x - site.x, end.y - site.y);
        Some(
            (d > vsdx_place::GLUE_TOLERANCE)
                .then(|| ("off_site", format!("{} pt from site", geom::format_num(d)))),
        )
    }

    /// endOf returns the connector's begin (begin true) or end view point:
    /// the From or To the walk derived, or, when that was not derived,
    /// the end recomputed from the shape indexed on demand. It reports
    /// false when the end cannot be derived.
    pub(crate) fn end_of(&mut self, id: u32, pl: &Placed, begin: bool) -> Option<Pt> {
        let end = if begin { &pl.obj.from } else { &pl.obj.to };
        if let Some(pt) = end.borrow().as_deref() {
            return Some(*pt);
        }
        let (x, y) = if begin {
            (vsdx_vsd::CELL_BEGIN_X, vsdx_vsd::CELL_BEGIN_Y)
        } else {
            (vsdx_vsd::CELL_END_X, vsdx_vsd::CELL_END_Y)
        };
        let s = self.shape_of(id, pl)?;
        end_point(self.r, &s, pl.frame, self.page_h, x, y)
            .ok()
            .map(|(pt, _)| pt)
    }

    /// boxOf returns the target's view box: the Box the walk derived, or,
    /// when that was not derived, the box of the shape indexed on demand.
    /// It reports false when the box cannot be derived.
    pub(crate) fn box_of(&mut self, id: u32, pl: &Placed) -> Option<GeomBox> {
        if let Some(b) = pl.obj.box_.borrow().as_deref() {
            return Some(*b);
        }
        let t = transform_of(self.r, &*self.shape_of(id, pl)?).ok()?;
        vsdx_place::box_(pl.frame, &t, self.page_h).ok()
    }

    /// sitePoint returns the target's connection site numbered n: the Sites
    /// the walk derived (with Sites or Full), or, when they were not
    /// derived, the one site of the shape indexed on demand (siteAt, so no
    /// site list is built just to scan it). It reports false when the
    /// target has no Connection row to glue to.
    pub(crate) fn site_point(&mut self, id: u32, pl: &Placed, n: i64) -> Option<Pt> {
        let sites = pl.obj.sites.borrow();
        if !sites.is_empty() {
            return sites.iter().find(|s| s.n == n).map(|s| s.pt);
        }
        if let Some(site) = pl.glued.get(&n) {
            return *site;
        }
        let s = self.shape_of(id, pl)?;
        let t = transform_of(self.r, &s).ok()?;
        site_at(self.r, &s, pl.frame, &t, self.page_h, n)
    }
}

/// siteNumber returns the 1-based point number of a Connections.Xn
/// ToCell, or false for any other ToCell.
pub(crate) fn site_number(to_cell: &str) -> Option<i64> {
    let rest = to_cell.strip_prefix(vsdx_vsd::TO_CELL_CONNECTION_PFX)?;
    if rest.is_empty() || !rest.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok().filter(|n| *n >= 1)
}
