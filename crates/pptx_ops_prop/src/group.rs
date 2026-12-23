use std::rc::Rc;
use std::sync::LazyLock;

use gostd::Result;
use gostd::math;
use gostd::strconv::format_float;
use ooxml_tree::Node;
use pptx_derive::{Pt, StoredGroupXfrm, StoredXfrm, Xfrm};
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;

use crate::*;

/// Bounds is an axis-aligned box in whole EMU of some coordinate space.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Bounds {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
}

/// FrameBounds returns the frame that encloses the objects' stored boxes in
/// their (common) parent's coordinate space: the union of each box with
/// width and height exchanged about its centre when its rotation is within
/// 45 degrees of 90 or 270 (derive.BoundsBox, the rule PowerPoint's saved
/// groups follow and the group-frame hazard checks), widened to whole EMU.
pub fn frame_bounds(hs: &[Rc<Handle>]) -> Result<Bounds> {
    let mut xs = Vec::new();
    for h in hs {
        let tr = transform_read(h, 0);
        if let Some(err) = tr.stored_err {
            let e = err_not_derived();
            gostd::bail!(wrap e; "{}: {e}: {err}", h.ref_().string());
        }
        xs.push(tr.stored.float());
    }
    bounds_of(&xs)
}

/// boundsOf returns the widened union bounds of the given transforms.
pub(crate) fn bounds_of(xs: &[Xfrm]) -> Result<Bounds> {
    if xs.is_empty() {
        gostd::bail!("no children");
    }
    let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for x in xs {
        let b = pptx_derive::bounds_box(*x);
        (x0, y0) = (math::min(x0, b.x), math::min(y0, b.y));
        (x1, y1) = (math::max(x1, b.x + b.w), math::max(y1, b.y + b.h));
    }
    Ok(Bounds {
        x0: math::to_int(x0.floor()),
        y0: math::to_int(y0.floor()),
        x1: math::to_int(x1.ceil()),
        y1: math::to_int(y1.ceil()),
    })
}

pub(crate) static PATH_GRP_XFRM: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("grpSpPr"), edit::a("xfrm")]));

/// SetGroupFrame makes branch i of a group store frames[i] (offset,
/// extent and child space; rotation and flips are not touched), writing
/// only the attributes whose values differ. Every value is checked
/// against its schema type.
pub fn set_group_frame(h: &Handle, frames: &[StoredGroupXfrm]) -> Result<()> {
    if frames.len() as i64 != h.branches() {
        let e = edit::err_branch();
        gostd::bail!(wrap e; "{e}: {} frames for {} mc:AlternateContent versions", frames.len(), h.branches());
    }
    let mut edits = Vec::new();
    for (i, f) in (0..).zip(frames) {
        let Some(x) = h.find_in(i, &PATH_GRP_XFRM) else {
            return Err(err_group_no_xfrm());
        };
        let s = &f.stored_xfrm;
        let mut es = Vec::new();
        for (el, attr, typ, v) in [
            ("off", "x", "a:CT_Point2D", s.x),
            ("off", "y", "a:CT_Point2D", s.y),
            ("ext", "cx", "a:CT_PositiveSize2D", s.w),
            ("ext", "cy", "a:CT_PositiveSize2D", s.h),
            ("chOff", "x", "a:CT_Point2D", f.ch_x),
            ("chOff", "y", "a:CT_Point2D", f.ch_y),
            ("chExt", "cx", "a:CT_PositiveSize2D", f.ch_w),
            ("chExt", "cy", "a:CT_PositiveSize2D", f.ch_h),
        ] {
            let v = v.0.to_string();
            edit::check_attr(typ, attr, &v).map_err(|err| {
                let e = err_inexpressible();
                gostd::errorf!(wrap e, err; "{e}: group frame {el}@{attr}: {err}")
            })?;
            let Some(e) = pptx_derive::child(x, pptx_derive::DML, el) else {
                gostd::bail!("group transform has no a:{el}");
            };
            if e.attr(attr).as_deref() == Some(v.as_str()) {
                continue;
            }
            es.push(attr_edit(&sub(&PATH_GRP_XFRM, edit::a(el)), attr, v));
        }
        edits.push(es);
    }
    h.apply_each(&edits)
}

/// Bake returns, for each branch of an object about to leave its group
/// for a container whose child-to-slide map is to, the stored transform
/// that keeps its slide-space box, rotation and flips (derive.Place under
/// its current groups, then derive.Unplace under to, rounded to whole
/// EMU), and whether every branch already stores (or inherits) exactly
/// that, so nothing need be written. It fails with ErrInexpressible when
/// the object's image is not a box (skew) or cannot be stored under to.
pub fn bake(h: &Handle, to: pptx_derive::Parent) -> Result<(Vec<StoredXfrm>, bool)> {
    let at = || h.ref_().string();
    let mut out = vec![StoredXfrm::default(); h.branches() as usize];
    let (mut same, mut bare) = (true, false);
    for (i, slot) in (0..).zip(&mut out) {
        let tr = transform_read(h, i);
        let e = err_inexpressible();
        if let Some(err) = tr.stored_err {
            // No transform: nothing to write when the group maps its
            // child space onto its container's exactly; otherwise where
            // the object is cannot be stated in the container's space.
            if h.parent_map(i).is_ok_and(|pm| pm == to) {
                bare = true;
                continue;
            }
            let nd = err_not_derived();
            gostd::bail!(wrap e, nd; "{}: {e} ({nd}: {err})", at());
        }
        if let Some(err) = tr.place_err {
            gostd::bail!(wrap e; "{}: {e}: {err}", at());
        }
        let local = pptx_derive::unplace(tr.placed.box_, to)
            .map_err(|err| gostd::errorf!(wrap err; "{}: {err}", at()))?;
        *slot = round(local);
        same = same && *slot == tr.stored;
        // The stored box must draw where the object is drawn now: a
        // child whose image under its groups is slightly skewed (within
        // derive.SkewTolerance, which reading accepts) would be squared.
        let (old, nw) = (tr.stored.float(), slot.float());
        let m2 = nw.matrix().then(to.m);
        for (k, (cx, cy)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .into_iter()
            .enumerate()
        {
            let a = tr.placed.m.apply(Pt {
                x: cx * old.w,
                y: cy * old.h,
            });
            let b = m2.apply(Pt {
                x: cx * nw.w,
                y: cy * nw.h,
            });
            let d = math::hypot(a.x - b.x, a.y - b.y);
            if d > BAKE_TOLERANCE {
                gostd::bail!(
                    wrap e;
                    "{}: {e}: outside its group it would move by {} pt at corner {k} (its image under the group is not exactly a box: skew {} degrees)",
                    at(),
                    format_float(d / pptx_derive::EMU_PER_POINT as f64, 'f', 3, 64),
                    format_float(tr.placed.skew, 'g', 3, 64)
                );
            }
        }
    }
    if bare && !same {
        let e = err_inexpressible();
        gostd::bail!(wrap e; "{}: {e}: one mc:AlternateContent version has no transform while another moves", at());
    }
    Ok((out, same))
}

/// BakeTolerance is how far, in EMU, a corner of an object may move when
/// object.ungroup stores its transform in the container's space: half of
/// what the views show (0.01 pt), so that rounding to whole EMU passes and
/// squaring a skewed image does not.
pub const BAKE_TOLERANCE: f64 = 63.5;

/// WriteStored makes branch i of the object store stored[i] (offset,
/// extent, rotation and flips), writing only what changes; an object
/// without a transform of its own gets one.
pub fn write_stored(h: &Handle, stored: &[StoredXfrm]) -> Result<()> {
    write_stored_(h, stored)
}

/// FitTolerance is how far, in EMU, object.fit may move a child: the new
/// frame is stored in whole EMU, so its map differs from the old one by
/// rounding (at most half an EMU per coordinate, at the frame's far
/// corner). It is far below what the views show (0.01 pt is 127 EMU).
pub const FIT_TOLERANCE: f64 = 2.0;

gostd::sentinel! {
    /// ErrNoChildren is returned for a group without child objects.
    pub fn err_no_children = "the group has no child objects"
}

/// FitFrames computes, for each branch of a group, the frame object.fit
/// stores: the child space becomes the bounds of the children (FrameBounds'
/// rule, in the group's child space), and the offset and extent the image
/// of those bounds under the group's current map, so that every child
/// keeps its slide-space place (within FitTolerance). Rotation and flips
/// stay. An extent that rounds to 0 is ErrInexpressible: the children's
/// boxes cannot be derived through it. It also reports whether any branch changes.
pub fn fit_frames(h: &Handle) -> Result<(Vec<StoredGroupXfrm>, bool)> {
    let inexpressible = |err: gostd::Error| {
        let e = err_inexpressible();
        gostd::errorf!(wrap e; "{e}: {err}")
    };
    let mut out = Vec::new();
    let mut changed = false;
    for i in 0..h.branches() {
        let g = h.elem(i);
        let old = pptx_derive::read_group_xfrm(pptx_derive::xfrm_elem(g)).map_err(|err| {
            let e = err_not_derived();
            gostd::errorf!(wrap e; "{e}: {err}")
        })?;
        let xs = child_xfrms(g)?;
        if xs.is_empty() {
            return Err(err_no_children());
        }
        let b = bounds_of(&xs)?;
        let gf = old.float();
        let m = gf.child_matrix().map_err(inexpressible)?;
        let sx = if gf.ch_w != 0.0 {
            gf.xfrm.w / gf.ch_w
        } else {
            1.0
        };
        let sy = if gf.ch_h != 0.0 {
            gf.xfrm.h / gf.ch_h
        } else {
            1.0
        };
        let (cw, ch) = (b.x1.wrapping_sub(b.x0), b.y1.wrapping_sub(b.y0));
        let (bw, bh) = (cw as f64, ch as f64);
        let c = m.apply(Pt {
            x: b.x0 as f64 + bw / 2.0,
            y: b.y0 as f64 + bh / 2.0,
        });
        let w = pptx_derive::round_emu(bw * sx);
        let hh = pptx_derive::round_emu(bh * sy);
        let mut nf = old;
        nf.stored_xfrm.x = pptx_derive::round_emu(c.x - w.0 as f64 / 2.0);
        nf.stored_xfrm.y = pptx_derive::round_emu(c.y - hh.0 as f64 / 2.0);
        (nf.stored_xfrm.w, nf.stored_xfrm.h) = (w, hh);
        (nf.ch_x, nf.ch_y) = (pptx_derive::EMU(b.x0), pptx_derive::EMU(b.y0));
        (nf.ch_w, nf.ch_h) = (pptx_derive::EMU(cw), pptx_derive::EMU(ch));
        let m2 = nf.float().child_matrix().map_err(inexpressible)?;
        for (x, y) in [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)] {
            let p = Pt {
                x: x as f64,
                y: y as f64,
            };
            let (a, z) = (m.apply(p), m2.apply(p));
            let d = math::hypot(a.x - z.x, a.y - z.y);
            if d > FIT_TOLERANCE {
                let e = err_inexpressible();
                gostd::bail!(wrap e; "{e}: refitting would move children by {} EMU", format_float(d, 'f', 2, 64));
            }
        }
        if w.0 == 0 && bw * sx != 0.0 || hh.0 == 0 && bh * sy != 0.0 {
            let e = err_inexpressible();
            gostd::bail!(wrap e; "{e}: refitting would round the group's extent to 0 and leave its children no box");
        }
        if nf != old {
            changed = true;
        }
        out.push(nf);
    }
    Ok((out, changed))
}

/// childXfrms reads the stored transforms of a group element's direct
/// children (the projected branch of a child mc:AlternateContent).
pub(crate) fn child_xfrms(g: Node) -> Result<Vec<Xfrm>> {
    let mut out = Vec::new();
    let mut add = |e: Node| -> Result<()> {
        let s = pptx_derive::read_xfrm(pptx_derive::xfrm_elem(e)).map_err(|err| {
            let nd = err_not_derived();
            gostd::errorf!(wrap nd; "{nd}: a child {}: {err}", e.name())
        })?;
        out.push(s.float());
        Ok(())
    };
    for e in g.elements() {
        if pptx_derive::is(e, pptx_derive::MC, "AlternateContent") {
            let Some(b) = pptx_derive::select_branch(e).node else {
                continue;
            };
            for c in b.elements() {
                if is_object_elem(c) {
                    add(c)?;
                }
            }
        } else if is_object_elem(e) {
            add(e)?;
        }
    }
    Ok(out)
}

/// isObjectElem reports whether e is a slide object element.
pub(crate) fn is_object_elem(e: Node) -> bool {
    match e.local() {
        "sp" | "cxnSp" | "grpSp" | "pic" | "graphicFrame" => pptx_derive::in_(e, pptx_derive::PML),
        "contentPart" => true,
        _ => false,
    }
}
