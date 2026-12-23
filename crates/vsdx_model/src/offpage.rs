use crate::*;
use geom::Pt;

/// How far, in points, an object may pass the page's edge and still be on
/// the page: lengths are stored in inches, so a last digit is no crossing.
const EDGE_TOLERANCE: f64 = 0.01;

/// off_page adds an off_page hazard, outside, for every object of a page
/// that lies wholly outside it ([`Page::beyond_edge`]).
pub(crate) fn off_page(p: &Page) {
    let mut hazards = p.hazards.borrow_mut();
    for o in p.objects.borrow().iter() {
        if let Some(("outside", detail)) = p.beyond_edge(o) {
            hazards.push(Hazard {
                kind: "off_page".into(),
                at: o.id.clone(),
                reason: "outside".into(),
                detail,
            });
        }
    }
}

impl Page {
    /// beyond_edge returns the reason and the detail of the off_page hazard
    /// of the object o of the page: outside when its box (or, for a 1-D
    /// shape, the box of both ends) lies wholly outside the page,
    /// crosses_edge when part of it does. A member of a group has none, its
    /// group stands for it; nor has an object without a box or ends, one of
    /// a master, or one of a page whose size is not derived.
    pub fn beyond_edge(&self, o: &Object) -> Option<(&'static str, String)> {
        let (page_w, page_h) = (self.w.get() * PPI, self.h.get() * PPI);
        if !self.has_size.get() || !(page_w > 0.0 && page_h > 0.0) || !o.parent.is_empty() {
            return None;
        }
        if vsdx_vsd::parse(&self.id.borrow()).is_ok_and(|a| a.kind == vsdx_vsd::KIND_MASTER) {
            return None;
        }
        let (from, to, box_) = (o.from.borrow(), o.to.borrow(), o.box_.borrow());
        let (x, y, w, h) = match (&*from, &*to, &*box_) {
            (Some(from), Some(to), _) => ends_box(from, to),
            (None, None, Some(b)) if o.kind != CONNECTOR => (b.x, b.y, b.w, b.h),
            _ => return None,
        };
        let past =
            |at: f64, len: f64, side: f64| at < -EDGE_TOLERANCE || at + len > side + EDGE_TOLERANCE;
        let (reason, how) = if wholly_outside(x, y, w, h, page_w, page_h) {
            ("outside", "lies outside")
        } else if past(x, w, page_w) || past(y, h, page_h) {
            ("crosses_edge", "extends past the edge of")
        } else {
            return None;
        };
        let [x, y, w, h, page_w, page_h] = [x, y, w, h, page_w, page_h].map(geom::format_num);
        let detail = format!("box [{x},{y},{w},{h}] {how} the page [0,0,{page_w},{page_h}]");
        Some((reason, detail))
    }
}

/// whollyOutside reports whether the box [x,y,w,h] in view points lies
/// wholly outside the page [0,0,pageW,pageH]: its right or bottom edge
/// is at or left of the page's left or top edge, or its left or top
/// edge is at or right of the page's right or bottom edge. A box that
/// only partly lies outside overlaps the page and is not wholly outside.
/// Chunk OPF.
pub(crate) fn wholly_outside(x: f64, y: f64, w: f64, h: f64, page_w: f64, page_h: f64) -> bool {
    x + w <= 0.0 || x >= page_w || y + h <= 0.0 || y >= page_h
}

/// endsBox returns the bounding box, in view points, of the 1-D ends
/// from and to: the smallest [x,y,w,h] holding both ends, so the ends
/// lie wholly outside the page exactly when their bounding box does.
/// Chunk OPF.
pub(crate) fn ends_box(from: &Pt, to: &Pt) -> (f64, f64, f64, f64) {
    let x = if to.x < from.x { to.x } else { from.x };
    let y = if to.y < from.y { to.y } else { from.y };
    (x, y, ends_box_w(from.x, to.x), ends_box_w(from.y, to.y))
}

/// endsBoxW returns the distance between a and b on one axis.
/// Chunk OPF.
pub(crate) fn ends_box_w(a: f64, b: f64) -> f64 {
    if a < b { b - a } else { a - b }
}
