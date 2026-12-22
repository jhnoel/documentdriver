use crate::*;
use gostd::math;
use ooxml_tree::Node;

/// PhRef is a placeholder reference (p:ph) as written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PhRef {
    /// "" when absent
    pub type_: String,
    /// "" when absent
    pub idx: String,
    pub has_type: bool,
}

/// ReadPh reads the p:ph of a shape's non-visual properties, if any. sp is
/// the object element (p:sp, p:pic, p:graphicFrame...).
pub fn read_ph(sp: Node) -> Option<PhRef> {
    let nv = sp
        .elements_seq()
        .find(|&nv| in_(nv, PML) && nv.local().len() >= 3 && nv.local().starts_with("nv"))?;
    let ph = path(nv, PML, &["nvPr", "ph"])?;
    let typ = ph.attr("type");
    Some(PhRef {
        has_type: typ.is_some(),
        type_: typ.unwrap_or_default().into_owned(),
        idx: attr_or_empty(ph, "idx"),
    })
}

impl PhRef {
    /// EffType is the placeholder type with the schema default applied: a p:ph
    /// without a type attribute is "obj" (ECMA-376 ST_PlaceholderType).
    pub fn eff_type(&self) -> String {
        if self.type_.is_empty() {
            "obj"
        } else {
            &self.type_
        }
        .to_string()
    }
}

/// matchTypes returns the first and second placeholder types to look for
/// when resolving a placeholder of type t against a layout or master.
pub(crate) fn match_types(t: &str) -> (&str, &str) {
    match t {
        "ctrTitle" => ("ctrTitle", "title"),
        "subTitle" => ("subTitle", "body"),
        "obj" => ("obj", "body"),
        _ => (t, ""),
    }
}

/// FindPlaceholder finds the placeholder in spTree (a layout's or master's
/// shape tree, searched including groups) that the placeholder ref
/// inherits from. A placeholder without a type takes the type of the
/// placeholder with the same idx in spTree, if there is one.
///
/// The priority follows LibreOffice's importer (oox/source/ppt,
/// PPTShape::findPlaceholder); PowerPoint's own rule is not documented:
/// same idx and first type, then first type, then same idx and second type,
/// then second type, then same idx alone. First and second types are
/// ctrTitle/title, subTitle/body, obj/body, otherwise the type itself.
pub fn find_placeholder(sp_tree: impl Into<Option<Node>>, ref_: &PhRef) -> Option<Node> {
    find_placeholder_(sp_tree, ref_)
}

/// PlaceholderChain returns an object's inheritance chain: the object
/// itself (FromSlide), then for a placeholder its matching layout
/// placeholder (FromLayout) and master placeholder (FromMaster), each when
/// found. The master is matched with the layout placeholder's own
/// reference when there is one. ref is the last reference matched (the
/// layout's when found), and ok reports whether the object is a
/// placeholder at all.
pub fn placeholder_chain(
    obj: Node,
    layout_tree: impl Into<Option<Node>>,
    master_tree: impl Into<Option<Node>>,
) -> (Vec<Link>, PhRef, bool) {
    let mut chain = vec![Link {
        elem: Some(obj),
        origin: FROM_SLIDE.into(),
    }];
    let Some(mut ref_) = read_ph(obj) else {
        return (chain, PhRef::default(), false);
    };
    if let Some(l) = find_placeholder(layout_tree, &ref_) {
        chain.push(Link {
            elem: Some(l),
            origin: FROM_LAYOUT.into(),
        });
        if let Some(lr) = read_ph(l) {
            ref_ = lr;
        }
    }
    if let Some(m) = find_placeholder(master_tree, &ref_) {
        chain.push(Link {
            elem: Some(m),
            origin: FROM_MASTER.into(),
        });
    }
    (chain, ref_, true)
}

/// findPlaceholder returns the best-matching placeholder for ref in spTree.
pub(crate) fn find_placeholder_(sp_tree: impl Into<Option<Node>>, ref_: &PhRef) -> Option<Node> {
    /// Collects the placeholders under n, in document order.
    fn walk(n: Node, all: &mut Vec<(Node, PhRef)>) {
        for c in n.elements_seq() {
            if is(c, PML, "grpSp") {
                walk(c, all);
            } else if is(c, MC, "AlternateContent") {
                if let Some(b) = select_branch(c).node {
                    walk(b, all);
                }
            } else if let Some(r) = read_ph(c) {
                all.push((c, r));
            }
        }
    }
    let mut all = Vec::new();
    walk(sp_tree.into()?, &mut all);
    let mut t = ref_.eff_type();
    if !ref_.has_type
        && !ref_.idx.is_empty()
        && let Some((_, ph)) = all.iter().find(|(_, ph)| ph.idx == ref_.idx)
    {
        t = ph.eff_type();
    }
    let (first, second) = match_types(&t);
    let mut best: [Option<Node>; 5] = [None; 5];
    for (node, ph) in &all {
        let same_idx = ph.idx == ref_.idx;
        let ct = ph.eff_type();
        let prio = if same_idx && ct == first {
            0
        } else if ct == first {
            1
        } else if !second.is_empty() && same_idx && ct == second {
            2
        } else if !second.is_empty() && ct == second {
            3
        } else if same_idx && !ref_.idx.is_empty() {
            4
        } else {
            continue;
        };
        best[prio].get_or_insert(*node);
    }
    best.into_iter().flatten().next()
}

/// MasterTextStyle names the master p:txStyles child that holds the text
/// defaults of a placeholder type: titleStyle for title and ctrTitle,
/// bodyStyle for body, subTitle and obj (and the content types chart, tbl,
/// dgm, media, clipArt, pic, which are body placeholders), otherStyle for
/// the rest (dt, ftr, sldNum, hdr).
pub fn master_text_style(ph_type: &str) -> String {
    match ph_type {
        "title" | "ctrTitle" => "titleStyle",
        "body" | "subTitle" | "obj" | "chart" | "tbl" | "dgm" | "media" | "clipArt" | "pic" => {
            "bodyStyle"
        }
        _ => "otherStyle",
    }
    .to_string()
}

/// GlueTolerance is the distance, in EMU, within which a glued connector
/// end counts as lying on its connection site. See StaleGlue.
pub const GLUE_TOLERANCE: f64 = 6350.0;

/// StaleGlue reports whether a glued end at end is off its site at site by
/// more than GlueTolerance, and then how far.
pub fn stale_glue(end: geom::Pt, site: geom::Pt) -> Option<f64> {
    let d = math::hypot(end.x - site.x, end.y - site.y);
    (d > GLUE_TOLERANCE).then_some(d)
}

/// GroupFrameTolerance is the distance, in EMU, by which a child may stick
/// out of its group's frame before a group-frame hazard is reported.
pub const GROUP_FRAME_TOLERANCE: f64 = 6350.0;

/// Corners returns the four corners of a placed box in slide space.
pub fn corners(p: Placed, w: f64, h: f64) -> [geom::Pt; 4] {
    [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| p.m.apply(Pt { x, y }))
}

/// BoundsBox is the axis-aligned box a rotated object occupies for group
/// frame purposes: its stored box, with width and height exchanged about
/// the centre when the rotation is within 45 degrees of 90 or 270. This is
/// the rule groups saved by PowerPoint follow in the corpus: children at
/// 270 degrees fill the frame with their exchanged extents, while children
/// at 7 degrees stay inside it only by their unrotated boxes (their
/// rotated corners stick out). PowerPoint's rule itself is not documented.
pub fn bounds_box(x: geom::GeomBox) -> geom::GeomBox {
    let mut r = x.rot % 180.0;
    if r < 0.0 {
        r += 180.0;
    }
    if (45.0..135.0).contains(&r) {
        let (cx, cy) = (x.x + x.w / 2.0, x.y + x.h / 2.0);
        return Xfrm {
            x: cx - x.h / 2.0,
            y: cy - x.w / 2.0,
            w: x.h,
            h: x.w,
            ..Default::default()
        };
    }
    Xfrm {
        x: x.x,
        y: x.y,
        w: x.w,
        h: x.h,
        ..Default::default()
    }
}

/// OutsideFrame reports how far, in the group's parent units (EMU at the
/// top level), the child's BoundsBox (in the group's child space) extends
/// beyond the group's child frame (chOff/chExt).
pub fn outside_frame(child: geom::GeomBox, g: GroupXfrm) -> f64 {
    let child = bounds_box(child);
    let (Ok(sx), Ok(sy)) = (axis_scale(g.xfrm.w, g.ch_w), axis_scale(g.xfrm.h, g.ch_h)) else {
        return 0.0;
    };
    let over = |lo: f64, hi: f64, flo: f64, fhi: f64| math::max(0.0, math::max(flo - lo, hi - fhi));
    let dx = over(child.x, child.x + child.w, g.ch_x, g.ch_x + g.ch_w) * sx;
    let dy = over(child.y, child.y + child.h, g.ch_y, g.ch_y + g.ch_h) * sy;
    math::hypot(dx, dy)
}
