use crate::*;
use geom::Pt;

/// offPage adds an off_page hazard for every top-level object of a page
/// whose box (or, for a 1-D shape, both ends) lies wholly outside the
/// page's [0, 0, W, H] in view points (the contract draft's off_page
/// hazard; page.set reports it when it moves the page edge past
/// objects, read reports what the file already holds). Detail:
/// "box [x,y,w,h] lies outside the page [0,0,W,H]" with geom.FormatNum
/// numbers. Pages whose size is not derived, masters, and objects
/// without a box or ends add nothing. Chunk OPF.
pub(crate) fn off_page(p: &Page) {
    if !p.has_size.get() {
        return;
    }
    if vsdx_vsd::parse(&p.id.borrow()).is_ok_and(|a| a.kind == vsdx_vsd::KIND_MASTER) {
        return;
    }
    let page_w = p.w.get() * PPI;
    let page_h = p.h.get() * PPI;
    if !(page_w > 0.0 && page_h > 0.0) {
        return;
    }
    let mut hazards = p.hazards.borrow_mut();
    for o in p.objects.borrow().iter() {
        if !o.parent.is_empty() {
            continue;
        }
        let (from, to, box_) = (o.from.borrow(), o.to.borrow(), o.box_.borrow());
        let (x, y, w, h) = match (&*from, &*to, &*box_) {
            (Some(from), Some(to), _) => ends_box(from, to),
            (None, None, Some(b)) if o.kind != CONNECTOR => (b.x, b.y, b.w, b.h),
            _ => continue,
        };
        if wholly_outside(x, y, w, h, page_w, page_h) {
            hazards.push(Hazard {
                kind: "off_page".into(),
                reason: "outside".into(),
                at: o.id.clone(),
                detail: off_page_detail(x, y, w, h, page_w, page_h),
            });
        }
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

/// offPageDetail returns the off_page hazard detail for the box
/// [x,y,w,h] in view points on a page [0,0,pageW,pageH] in view points.
/// Chunk OPF.
pub(crate) fn off_page_detail(x: f64, y: f64, w: f64, h: f64, page_w: f64, page_h: f64) -> String {
    let [x, y, w, h, page_w, page_h] = [x, y, w, h, page_w, page_h].map(geom::format_num);
    format!("box [{x},{y},{w},{h}] lies outside the page [0,0,{page_w},{page_h}]")
}
