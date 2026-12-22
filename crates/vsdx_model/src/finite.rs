use crate::*;
use geom::{GeomBox, Pt};
use std::collections::HashSet;
use std::rc::Rc;

/// finite reports whether every v is neither NaN nor infinite: x-x
/// is 0 for every finite x and NaN for NaN and both infinities.
pub(crate) fn finite(v: &[f64]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// finitePts reports whether every point of pts is finite.
pub(crate) fn finite_pts(pts: &[Pt]) -> bool {
    pts.iter().all(|p| finite(&[p.x, p.y]))
}

/// unreadableProp returns the first property of obj whose derived
/// value is not a finite number (a stored length that is finite in
/// inches can overflow in points: PinX 1E+307), "" when every value
/// read shows is finite. Such an object cannot be shown (JSON has no
/// infinity), so the builder leaves it out with a note (contract §10).
pub(crate) fn unreadable_prop(obj: &Object) -> &'static str {
    let bad_box = |b: &GeomBox| !finite(&[b.x, b.y, b.w, b.h, b.rot]);
    let bad_pt = |p: &Option<Rc<Pt>>| p.as_deref().is_some_and(|p| !finite(&[p.x, p.y]));
    if obj.box_.borrow().as_deref().is_some_and(bad_box) {
        return "box";
    }
    if !finite_pts(&obj.points.borrow()) {
        return "points";
    }
    if bad_pt(&obj.from.borrow()) {
        return "from";
    }
    if bad_pt(&obj.to.borrow()) {
        return "to";
    }
    if obj
        .line
        .borrow()
        .as_deref()
        .is_some_and(|l| l.has_w && !finite(&[l.w]))
    {
        return "line";
    }
    if obj
        .shadow
        .borrow()
        .as_deref()
        .is_some_and(|s| s.has_offset && !finite(&s.offset))
    {
        return "shadow";
    }
    if obj
        .paths
        .borrow()
        .iter()
        .flatten()
        .any(|p| !finite_pts(&p.points))
    {
        return "paths";
    }
    if obj.text_block.borrow().as_deref().is_some_and(|tb| {
        (tb.has_box.get() && bad_box(&tb.box_.get())) || (tb.has_margins && !finite(&tb.margins))
    }) {
        return "text_block";
    }
    if obj
        .sites
        .borrow()
        .iter()
        .any(|s| !finite(&[s.pt.x, s.pt.y]))
    {
        return "sites";
    }
    ""
}

/// dropUnreadable removes from p every object with a value that is not
/// finite (unreadableProp), with a note at its address, and the
/// connections of each removed connector. Its children stay: each is
/// judged on its own values.
pub(crate) fn drop_unreadable(p: &Page) {
    let mut dropped = HashSet::new();
    p.objects.borrow_mut().retain(|obj| {
        let prop = unreadable_prop(obj);
        if prop.is_empty() {
            return true;
        }
        dropped.insert(obj.id.clone());
        note(
            p,
            &obj.id,
            format!("the object is left out: its {prop} is not a finite number in points"),
        );
        false
    });
    if !dropped.is_empty() {
        p.connections
            .borrow_mut()
            .retain(|c| !dropped.contains(&c.connector));
    }
}

/// note adds a note at address at to p.
pub(crate) fn note(p: &Page, at: &str, reason: impl Into<String>) {
    p.notes.borrow_mut().push(vsdx_doc::Note {
        at: at.into(),
        reason: reason.into(),
    });
}

/// finiteSize reports whether a page size in inches is finite in points.
pub(crate) fn finite_size(w: f64, h: f64) -> bool {
    finite(&[w * PPI, h * PPI])
}
