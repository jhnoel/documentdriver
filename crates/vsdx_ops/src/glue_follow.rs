use crate::*;
use gostd::{Result, strconv};
use ooxml_tree::Node;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use vsdx_edit::{GlueEnd, MovedEnd};
use vsdx_formula::GlueKind;

// The reasons followGlue leaves an end where it was: those of the hazard
// stale_connector (plan::HAZARD_KINDS).
pub(crate) const FOLLOW_ROUTE: &str = "route_geometry";
pub(crate) const FOLLOW_FORMULA: &str = "formula_not_evaluated";
pub(crate) const FOLLOW_SITE: &str = "site_not_derived";
pub(crate) const FOLLOW_CHAIN: &str = "target_moved";

/// followRow is the glue of one connector end, read once from the
/// page's Connect rows: the target's stored ID (none when it is not a
/// number) and cell, and how many rows the end has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FollowRow {
    pub(crate) to_id: Option<u32>,
    pub(crate) to_cell: String,
    pub(crate) rows: i64,
}

/// followKey names one end of one connector by its stored ID.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct FollowKey {
    pub(crate) id: u32,
    pub(crate) begin: bool,
}

/// followConn is one connector with the ends followGlue moves: the
/// connector's address and stored ID, and for each end (0 the begin, 1
/// the end) that follows, the glue it follows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FollowConn {
    pub(crate) addr: String,
    pub(crate) id: u32,
    pub(crate) follow: [Option<AddGlue>; 2],
}

/// Followed is what followConnector did: the connector's followed ends
/// are left stale for a reason, or it moved (or not) with a stale detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Followed {
    Left(&'static str),
    Unchanged,
    Moved(String),
}

/// followGlue moves the point-glued connector ends that a move,
/// resize, rotation or flip of a shape left off their sites (ends,
/// from edit.MoveShape, on the page of pageAddr) onto their sites'
/// new positions, after every write of the op (so a group's scaled
/// children are in place). The site is the target's connection point
/// through its pin, LocPin, angle, flips and every group parent
/// (addLocate and place.Site, as point glue places an end); the end
/// is written as a point glue without a point writes it, through
/// edit.SetConnectorEnds, with the end's glue formula and Connect row
/// kept (only values change), the connector's transform cells
/// re-evaluated (evalTransform) and Geometry1 rewritten as a
/// straight line. An end is left where it was, named in stale with
/// its reason, when its glue is whole-shape glue (Visio re-walks
/// it), glue to another cell, its connector's geometry is a route
/// (anything but one MoveTo and one LineTo), its connector's frame or
/// transform cannot be derived or is bound to a formula vsdx does not
/// evaluate, its end cell is not stored on the connector or holds a
/// formula other than the point glue its Connect row names, its site
/// cannot be derived or its target's Connections cells were left
/// stale (staleCells, "<shape> <cell>" entries), or its target is
/// itself a connector this call moves. Connect rows are indexed once
/// and the page is walked once, so the cost is linear in the page.
/// It returns the connectors it changed and the stale detail: a
/// moved dynamic connector's "<address> route", a moved connector's
/// dependents endsStale names, and the ends left stale.
pub(crate) fn follow_glue(
    ws: &vsdx_edit::Workspace,
    page_addr: &str,
    ends: &[MovedEnd],
    stale_cells: &[String],
) -> Result<(Vec<String>, String)> {
    if ends.is_empty() {
        return Ok((Vec::new(), String::new()));
    }
    let pa = vsdx_vsd::parse(page_addr)?;
    let d = vsdx_doc::open(&ws.package())?;
    let r = vsdx_inherit::new(&d);
    let pg = add_load_page(ws, &r, pa.container, pa.page_dup)?;
    let Some(root) = pg.root else {
        return Ok((Vec::new(), String::new()));
    };
    let (rows, targets) = follow_index(root);
    let site_stale = follow_stale_sites(stale_cells);

    let mut conns: Vec<FollowConn> = Vec::new();
    let mut by_id: HashMap<u32, usize> = HashMap::new();
    let (mut left, mut routes) = (Vec::new(), Vec::new());
    let mut leave = |e: MovedEnd, reason| {
        left.push(e.string());
        ws.leave_end(e, reason);
    };
    let mut wanted = BTreeMap::new();
    for e in ends {
        let row = rows
            .get(&FollowKey {
                id: e.id,
                begin: e.begin,
            })
            .filter(|row| row.rows == 1);
        let Some((to_id, to_cell)) = row.and_then(|row| Some((row.to_id?, &row.to_cell))) else {
            leave(e.clone(), FOLLOW_SITE);
            continue;
        };
        if to_cell == vsdx_vsd::TO_CELL_PIN {
            // Visio routes it again; read says when it is outside the shape.
            routes.push(format!("{} route", e.connector));
            continue;
        }
        let point = to_cell
            .strip_prefix(vsdx_vsd::TO_CELL_CONNECTION_PFX)
            .and_then(|after| strconv::atoi(after).ok());
        let Some(point) = point.filter(|p| *p >= 1) else {
            leave(e.clone(), FOLLOW_SITE);
            continue;
        };
        let at = *by_id.entry(e.id).or_insert_with(|| {
            conns.push(FollowConn {
                addr: e.connector.clone(),
                id: e.id,
                ..Default::default()
            });
            conns.len() - 1
        });
        let target = vsdx_vsd::shape_id(page_addr, to_id, 1);
        wanted.insert(conns[at].addr.clone(), true);
        wanted.insert(target.clone(), true);
        conns[at].follow[follow_end_index(e.begin)] = Some(AddGlue {
            target,
            id: to_id,
            point,
            has_point: true,
            ..Default::default()
        });
    }
    let located = add_locate(ws, &pg, page_addr, &wanted, &r);
    let part = connector_page_part(ws, &d, &pa)?;
    let mut changed = Vec::new();
    let mut stale_parts = Vec::new();
    for c in &conns {
        match follow_connector(ws, &r, &part, &pg, &located, c, &by_id, &site_stale)? {
            Followed::Left(reason) => {
                for (k, _) in c.follow.iter().enumerate().filter(|(_, f)| f.is_some()) {
                    leave(
                        MovedEnd {
                            connector: c.addr.clone(),
                            id: c.id,
                            begin: k == 0,
                        },
                        reason,
                    );
                }
            }
            Followed::Unchanged => {}
            Followed::Moved(stale) => {
                changed.push(c.addr.clone());
                if !stale.is_empty() {
                    stale_parts.push(stale);
                }
                let glued = targets.get(&c.id);
                if glued.is_some_and(Vec::is_empty) {
                    stale_parts.push(format!("glue to {}", c.addr));
                }
                for key in glued.into_iter().flatten() {
                    leave(
                        MovedEnd {
                            connector: vsdx_vsd::shape_id(page_addr, key.id, 1),
                            id: key.id,
                            begin: key.begin,
                        },
                        FOLLOW_CHAIN,
                    );
                }
            }
        }
    }
    stale_parts.extend(routes);
    stale_parts.extend(left);
    Ok((changed, stale_parts.join("; ")))
}

/// followConnector moves the followed ends of one connector onto
/// their sites. It returns whether it changed anything and the
/// connector's stale detail, or, writing nothing, the reason the
/// connector's followed ends are left stale. An error is a failed
/// write, which fails the op.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow_connector(
    ws: &vsdx_edit::Workspace,
    r: &Rc<vsdx_inherit::Resolver>,
    part: &str,
    pg: &AddPage,
    located: &BTreeMap<String, AddLocated>,
    c: &FollowConn,
    by_id: &HashMap<u32, usize>,
    site_stale: &BTreeSet<String>,
) -> Result<Followed> {
    let left = |reason| Ok(Followed::Left(reason));
    let Some((loc, node)) = located
        .get(&c.addr)
        .filter(|loc| loc.ok)
        .and_then(|loc| Some((loc, loc.node?)))
    else {
        return left(FOLLOW_FORMULA);
    };
    if !move_ancestors_ok(r, node) {
        return left(FOLLOW_FORMULA);
    }
    let cur = EndsCurrent {
        r: r.clone(),
        h: text_shape_of(node),
        node: None,
    };
    let h = Some(&*cur.h);
    if r.cell(h, &vsdx_sheet::shape_cell(vsdx_vsd::CELL_BEGIN_X))
        .is_none()
    {
        return left(FOLLOW_FORMULA);
    }
    if check_connector_editable(r, h, &c.addr, "at").is_err() {
        return left(FOLLOW_FORMULA);
    }
    let Some(inherited_move_to) = follow_geometry(r, h, node) else {
        return left(FOLLOW_ROUTE);
    };
    let names = [
        [vsdx_vsd::CELL_BEGIN_X, vsdx_vsd::CELL_BEGIN_Y],
        [vsdx_vsd::CELL_END_X, vsdx_vsd::CELL_END_Y],
    ];
    let mut ends: [GlueEnd; 2] = Default::default();
    let mut moved = false;
    for (k, end) in ends.iter_mut().enumerate() {
        let (Some(x), Some(y)) = (cur.number(names[k][0]), cur.number(names[k][1])) else {
            return left(FOLLOW_FORMULA);
        };
        *end = GlueEnd {
            x,
            y,
            keep_formula: true,
            keep_connect: true,
            ..Default::default()
        };
        let Some(glue) = &c.follow[k] else {
            continue;
        };
        if by_id.contains_key(&glue.id) {
            return left(FOLLOW_CHAIN);
        }
        if site_stale.contains(&glue.target) {
            return left(FOLLOW_SITE);
        }
        if let Some(reason) = follow_end_cells(r, h, names[k], glue.id, glue.point) {
            return left(reason);
        }
        let Ok(site) = add_site_view(glue, located, "at", pg.height) else {
            return left(FOLLOW_SITE);
        };
        match add_view_to_parent(loc.f, site, pg.height) {
            Some((px, py)) if px.is_finite() && py.is_finite() => (end.x, end.y) = (px, py),
            _ => return left(FOLLOW_SITE),
        }
        moved |= end.x != x || end.y != y;
    }
    if !moved {
        return Ok(Followed::Unchanged);
    }
    let [begin, end] = ends;
    let (begin_y, end_y) = (begin.y, end.y);
    let tr = match eval_transform(r, h, &c.addr, "at", begin.x, begin.y, end.x, end.y) {
        Ok(tr) if tr.width.is_finite() => tr,
        _ => return left(FOLLOW_FORMULA),
    };
    let line = is_line_transform(r, h);
    if let Some(row) = inherited_move_to
        && !inherited_move_to_ok(row, geometry1_y(line, tr, begin_y, end_y).0)
    {
        return left(FOLLOW_ROUTE);
    }
    let written = ws.set_connector_ends(&c.addr, &tr.connector_ends(begin, end));
    if let Err(e) = &written {
        move_edit_error(e)?;
    }
    let mut changed = written?;
    changed |= materialise_transform(ws, r, h, &c.addr, tr)?;
    changed |= write_geometry1(ws, part, &c.addr, node, line, tr, begin_y, end_y)?;
    if !changed {
        return Ok(Followed::Unchanged);
    }
    if is_dynamic_connector(r, h) {
        return Ok(Followed::Moved(format!("{} route", c.addr)));
    }
    Ok(Followed::Moved(ends_stale(node, &c.addr)))
}

/// followEndCells returns why one followed end's cells (names: its X
/// and Y) cannot take a new value with their formula kept, or none: each
/// must be stored on the connector (locally or as F="Inh"), and its
/// formula, when it has one, must be the point glue to connection
/// point of sheet toID, the glue its Connect row names, so the value
/// written is what the formula computes.
pub(crate) fn follow_end_cells(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    names: [&str; 2],
    to_id: u32,
    point: i64,
) -> Option<&'static str> {
    for name in names {
        let cell = match r.cell(h, &vsdx_sheet::shape_cell(name.to_string())) {
            Some((cell, origin))
                if origin == vsdx_inherit::LOCAL || origin == vsdx_inherit::INHERITED =>
            {
                cell
            }
            _ => return Some(FOLLOW_FORMULA),
        };
        if !cell.has_f || cell.f.is_empty() {
            continue;
        }
        if !vsdx_formula::glue_form(&cell.f)
            .is_some_and(|g| g.kind == GlueKind::GluePoint && g.sheet == to_id && g.point == point)
        {
            return Some(FOLLOW_FORMULA);
        }
    }
    None
}

/// followEndIndex returns the index of an end in followConn's arrays:
/// 0 for the begin, 1 for the end.
pub(crate) fn follow_end_index(begin: bool) -> usize {
    if begin { 0 } else { 1 }
}

/// followIndex reads the page's Connect rows once: the glue of every
/// connector end (BeginX or EndX FromCell), and by the stored ID of a
/// shape the ends glued to it (none for one only other cells are glued to).
pub(crate) fn follow_index(
    root: Node,
) -> (HashMap<FollowKey, FollowRow>, HashMap<u32, Vec<FollowKey>>) {
    let mut rows: HashMap<FollowKey, FollowRow> = HashMap::new();
    let mut targets: HashMap<u32, Vec<FollowKey>> = HashMap::new();
    for child in root
        .elements_seq()
        .filter(|c| c.local() == vsdx_vsd::ELEM_CONNECTS && vsdx_vsd::is_main(c.space()))
    {
        for c in child
            .elements_seq()
            .filter(|c| c.local() == vsdx_vsd::ELEM_CONNECT)
        {
            let to_id = connect_id_of(c, "ToSheet");
            let glued = to_id.map(|to_id| targets.entry(to_id).or_default());
            let from_cell = attr_of(c, "FromCell");
            if from_cell != vsdx_vsd::FROM_CELL_BEGIN && from_cell != vsdx_vsd::FROM_CELL_END {
                continue;
            }
            let Some(id) = connect_id_of(c, "FromSheet") else {
                continue;
            };
            let key = FollowKey {
                id,
                begin: from_cell == vsdx_vsd::FROM_CELL_BEGIN,
            };
            if let Some(glued) = glued {
                glued.push(key);
            }
            let row = rows.entry(key).or_default();
            row.rows += 1;
            row.to_id = to_id;
            row.to_cell = attr_of(c, "ToCell");
        }
    }
    (rows, targets)
}

/// followStaleSites returns the shapes whose Connections cells an
/// earlier write of the op left stale, from "<shape> <cell>" entries
/// (RecomputeShape's form): their cached sites are not where the
/// shape's formulas put them.
pub(crate) fn follow_stale_sites(entries: &[String]) -> BTreeSet<String> {
    entries
        .iter()
        .filter_map(|e| e.split_once(' '))
        .filter(|(_, cell)| cell.starts_with("Connections."))
        .map(|(shape, _)| shape.to_string())
        .collect()
}

/// geoRow is one effective Geometry row: its type, its element and
/// whether the shape itself stores it.
struct GeoRow {
    typ: String,
    node: Node,
    local: bool,
}

/// GeoRows gathers the Geometry sections and rows of a shape over its
/// master's.
#[derive(Default)]
struct GeoRows {
    rows: BTreeMap<i64, GeoRow>,
    sections: BTreeSet<String>,
}

impl GeoRows {
    /// add lays the Geometry of shape over what is there.
    fn add(&mut self, shape: Node, local: bool) {
        for sec in shape.elements_seq() {
            if sec.local() != vsdx_vsd::ELEM_SECTION
                || !vsdx_vsd::is_main(sec.space())
                || attr_of(sec, "N") != vsdx_vsd::SECTION_GEOMETRY
            {
                continue;
            }
            let ix = attr_of(sec, "IX");
            if attr_of(sec, "Del") == "1" {
                self.sections.remove(&ix);
                self.rows.clear();
                continue;
            }
            self.sections.insert(ix);
            for row in sec
                .elements_seq()
                .filter(|row| row.local() == vsdx_vsd::ELEM_ROW)
            {
                let Ok(rix) = strconv::atoi(&attr_of(row, "IX")) else {
                    continue;
                };
                if attr_of(row, "Del") == "1" {
                    self.rows.remove(&rix);
                    continue;
                }
                let typ = match row.attr("T") {
                    Some(t) => t.into_owned(),
                    None => self
                        .rows
                        .get(&rix)
                        .map(|r| r.typ.clone())
                        .unwrap_or_default(),
                };
                self.rows.insert(
                    rix,
                    GeoRow {
                        typ,
                        node: row,
                        local,
                    },
                );
            }
        }
    }
}

/// followGeometry reports whether the connector's effective
/// geometry is the straight line writeGeometry1 rewrites: one
/// Geometry section whose rows, the shape's own over its master's
/// (matched by IX, rows and sections with Del="1" removed), are one
/// MoveTo then one LineTo, the LineTo stored on the shape (only
/// stored rows are rewritten). A MoveTo the shape inherits is
/// returned, for the caller to check that it already sits where the
/// rewrite would put it. Anything else (a routed connector, an arc,
/// a second path) is a route only Visio redraws.
pub(crate) fn follow_geometry(
    r: &vsdx_inherit::Resolver,
    h: Option<&vsdx_inherit::Shape>,
    node: Node,
) -> Option<Option<Node>> {
    let mut geo = GeoRows::default();
    if let Some(master) = r
        .master_shape(h)
        .and_then(|ms| ms.sheet.borrow().as_ref()?.node)
    {
        geo.add(master, false);
    }
    geo.add(node, true);
    if geo.sections.len() != 1 || geo.rows.len() != 2 {
        return None;
    }
    let mut rows = geo.rows.values();
    let (move_to, line_to) = (rows.next()?, rows.next()?);
    if move_to.typ != "MoveTo" || line_to.typ != "LineTo" || !line_to.local {
        return None;
    }
    Some(if move_to.local {
        None
    } else {
        Some(move_to.node)
    })
}

/// inheritedMoveToOK reports whether an inherited MoveTo row (a
/// master's) already holds X 0 and Y y, where writeGeometry1 would
/// put the shape's own MoveTo, so leaving it inherited draws the
/// connector's straight line.
pub(crate) fn inherited_move_to_ok(row: Node, y: f64) -> bool {
    let holds = |name: &str, want: f64| {
        row.elements_seq()
            .filter(|c| c.local() == vsdx_vsd::ELEM_CELL && attr_of(*c, "N") == name)
            .last()
            .and_then(|c| vsdx_vsd::number(&attr_of(c, "V")))
            .is_some_and(|f| vsdx_vsd::format_inches(f) == vsdx_vsd::format_inches(want))
    };
    holds("X", 0.0) && holds("Y", y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_stale_sites() {
        let entries = [
            "page0/s2 Connections.X1",
            "page0/s3 Width",
            "page0/s4",
            "page0/s2 Connections.Y1",
        ]
        .map(String::from);
        assert_eq!(
            follow_stale_sites(&entries),
            BTreeSet::from(["page0/s2".to_string()])
        );
    }

    #[test]
    fn indexes_connects() {
        let doc = ooxml_tree::parse_string(
            "<PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Connects>\
             <Connect FromSheet='3' FromCell='BeginX' ToSheet='1' ToCell='Connections.X2'/>\
             <Connect FromSheet='3' FromCell='EndX' ToSheet='x' ToCell='PinX'/>\
             <Connect FromSheet='4' FromCell='Width' ToSheet='3' ToCell='PinX'/>\
             </Connects></PageContents>",
        )
        .unwrap();
        let (rows, targets) = follow_index(doc.root().unwrap());
        let begin = FollowKey { id: 3, begin: true };
        assert_eq!(targets, HashMap::from([(1, vec![begin]), (3, vec![])]));
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[&FollowKey { id: 3, begin: true }],
            FollowRow {
                to_id: Some(1),
                to_cell: "Connections.X2".into(),
                rows: 1
            }
        );
        assert_eq!(
            rows[&FollowKey {
                id: 3,
                begin: false
            }]
                .to_id,
            None
        );
        assert_eq!(
            current_glue(doc.root().unwrap(), 3, true),
            (1, 2, false, true)
        );
        assert_eq!(
            current_glue(doc.root().unwrap(), 4, true),
            (0, 0, false, false)
        );
    }

    #[test]
    fn checks_an_inherited_move_to() {
        let doc = ooxml_tree::parse_string(
            "<Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0.5'/></Row>",
        )
        .unwrap();
        let row = doc.root().unwrap();
        assert!(inherited_move_to_ok(row, 0.5));
        assert!(!inherited_move_to_ok(row, 0.25));
    }
}
