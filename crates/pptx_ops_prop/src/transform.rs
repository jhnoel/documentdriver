use std::collections::BTreeMap;
use std::rc::Rc;

use gostd::Result;
use gostd::strconv::format_float;
use ooxml_tree::Node;
use pptx_derive::{Pt, StoredXfrm, Val, Xfrm};
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;

use crate::*;

/// Units select how lengths are shown: "pt" (the default) or "emu", as in
/// the views.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Units(pub String);

/// Units.
pub const PT: &str = "pt";

pub const EMU: &str = "emu";

impl Units {
    /// Length formats a length in EMU as the views show it in u.
    pub fn length(&self, emu: f64) -> String {
        if self.0 == EMU {
            return pptx_derive::format_num(emu);
        }
        pptx_derive::format_num(emu / pptx_derive::EMU_PER_POINT as f64)
    }

    /// ToEMU converts a length given in u to EMU.
    pub fn to_emu(&self, v: f64) -> f64 {
        if self.0 == EMU {
            return v;
        }
        v * pptx_derive::EMU_PER_POINT as f64
    }

    /// of_emu converts a length in EMU to u.
    pub fn of_emu(&self, v: f64) -> f64 {
        if self.0 == EMU {
            return v;
        }
        v / pptx_derive::EMU_PER_POINT as f64
    }
}

/// ShowRot formats a rotation in degrees as the views show it, with a
/// whole turn shown as 0.
pub fn show_rot(deg: f64) -> String {
    let s = pptx_derive::format_num(deg);
    if s == "360" { "0".to_string() } else { s }
}

/// Transform returns the transform codec: the object's slide-space box,
/// rotation and flips (derive.Xfrm, lengths in EMU), shown in units u.
/// Writes go through derive.Unplace for each branch's parent map, so they
/// are exact under rotated and flipped groups or fail with
/// ErrInexpressible.
pub fn transform(u: &Units) -> Codec<Xfrm> {
    let u = u.clone();
    Codec {
        name: "transform".into(),
        read: Rc::new(read_transform),
        write: Rc::new(|h: &Handle, x: &Xfrm| write_transform(h, *x)),
        show: Rc::new(move |x: &Xfrm| {
            format!(
                "box=[{} {} {} {}] rot={} flipH={} flipV={}",
                u.length(x.x),
                u.length(x.y),
                u.length(x.w),
                u.length(x.h),
                show_rot(x.rot),
                x.flip_h,
                x.flip_v
            )
        }),
    }
}

/// readTransform is the read half shared with the read model:
/// derive.ReadTransform over the branch's inheritance chain and parent map.
pub(crate) fn read_transform(h: &Handle, i: i64) -> Val<Xfrm> {
    transform_read(h, i).box_()
}

/// transformRead reads branch i's transform through its inheritance chain and parent map.
pub(crate) fn transform_read(h: &Handle, i: i64) -> pptx_derive::TransformRead {
    let chain = match h.chain(i) {
        Ok(chain) => chain,
        Err(err) => {
            return pptx_derive::TransformRead {
                stored_err: Some(err),
                ..Default::default()
            };
        }
    };
    match h.parent_map(i) {
        Ok(pm) => pptx_derive::read_transform(&chain, pm, None),
        Err(err) => pptx_derive::read_transform(&chain, pptx_derive::Parent::default(), Some(&err)),
    }
}

/// xfrmPath returns the path from an object element to its own transform
/// element, whether or not it exists yet.
pub(crate) fn xfrm_path(e: Node) -> Result<edit::Path> {
    for c in e.elements_seq() {
        if pptx_derive::is(c, pptx_derive::PML, "spPr") {
            return Ok(ooxml_edit::Path(vec![edit::p("spPr"), edit::a("xfrm")]));
        }
        if pptx_derive::is(c, pptx_derive::PML, "grpSpPr") {
            return Ok(ooxml_edit::Path(vec![edit::p("grpSpPr"), edit::a("xfrm")]));
        }
        // p:xfrm of a graphic frame, p14:xfrm of a content part
        if c.local() == "xfrm" {
            return Ok(ooxml_edit::Path(vec![edit::q(
                c.space(),
                c.prefix(),
                "xfrm",
            )]));
        }
    }
    gostd::bail!("{} has no shape properties to hold a transform", e.name())
}

/// DropInvalid removes, from the object's own transform element in every
/// branch, each named attribute (rot, flipH, flipV) whose stored text is
/// not a value of its schema type. An operation calls it for the
/// attributes it is about to set: a value the file already has wrong must
/// not stop it from being overwritten, and once it is gone the transform
/// reads with the attribute's default until the new value is written.
/// Attributes the operation does not set are left as they are.
pub fn drop_invalid(h: &Handle, names: &[&str]) -> Result<()> {
    for i in 0..h.branches() {
        let Ok(path) = xfrm_path(h.elem(i)) else {
            return Ok(()); // no transform element: nothing stored to be wrong
        };
        let Some(x) = h.find_in(i, &path) else {
            continue;
        };
        let ctype = if pptx_derive::is(h.elem(i), pptx_derive::PML, "grpSp") {
            "a:CT_GroupTransform2D"
        } else {
            "a:CT_Transform2D"
        };
        for name in names {
            let Some(v) = x.attr(name) else {
                continue;
            };
            if edit::check_attr(ctype, name, &v).is_err() {
                h.remove_attr(&path, name)?;
            }
        }
    }
    Ok(())
}

gostd::sentinel! {
    /// errGroupNoXfrm is returned when a group stores no transform: its child
    /// space cannot be derived, so none can be inserted.
    pub(crate) fn err_group_no_xfrm = "group stores no transform; its child space is unknown, so none is inserted"
}

/// storedEdits returns the attribute edits that make the transform element
/// at path store s, leaving every attribute that already reads as its
/// target value untouched (including flipH="true" for true, and an absent
/// rot, flipH or flipV for its schema default). A fresh element, just
/// inserted, gets its offset and extent written in full.
pub(crate) fn stored_edits(
    x: Option<Node>,
    path: &edit::Path,
    s: StoredXfrm,
    fresh: bool,
) -> Result<Vec<edit::AttrEdit>> {
    let cur = if fresh {
        StoredXfrm::default()
    } else {
        pptx_derive::read_xfrm(x)?
    };
    let off = sub(path, edit::a("off"));
    let ext = sub(path, edit::a("ext"));
    let mut out = Vec::new();
    for (p, name, have, want) in [
        (&off, "x", cur.x.0, s.x.0),
        (&off, "y", cur.y.0, s.y.0),
        (&ext, "cx", cur.w.0, s.w.0),
        (&ext, "cy", cur.h.0, s.h.0),
        (path, "rot", cur.rot.0, s.rot.0),
    ] {
        if have != want || (fresh && name != "rot") {
            out.push(attr_edit(p, name, want.to_string()));
        }
    }
    for (name, have, want) in [
        ("flipH", cur.flip_h, s.flip_h),
        ("flipV", cur.flip_v, s.flip_v),
    ] {
        if have != want {
            out.push(attr_edit(
                path,
                name,
                if want { "1" } else { "0" }.to_string(),
            ));
        }
    }
    // Every stored value in its schema type (a:ST_Coordinate,
    // a:ST_PositiveCoordinate, a:ST_Angle): a box or rotation that
    // rounds outside them cannot be stored.
    for e in &out {
        edit::check_attr(xfrm_attr_type(&e.name), &e.name, &e.value).map_err(|err| {
            let ie = err_inexpressible();
            gostd::errorf!(wrap ie, err; "{ie}: {err}")
        })?;
    }
    Ok(out)
}

/// xfrmAttrTypes are the complex types holding each attribute a
/// transform write sets.
fn xfrm_attr_type(name: &str) -> &'static str {
    match name {
        "x" | "y" => "a:CT_Point2D",
        "cx" | "cy" => "a:CT_PositiveSize2D",
        _ => "a:CT_Transform2D",
    }
}

/// storableEMU reports whether v EMU can be rounded to an int64 and
/// added to a stored coordinate without wrapping: far beyond any
/// coordinate the schema allows (a:ST_Coordinate is under 2^45), so the
/// schema check of the sum, not this, refuses a value out of range.
pub(crate) fn storable_emu(v: f64) -> bool {
    v.abs() < (1i64 << 60) as f64
}

/// round stores a local transform in whole EMU and 60000ths of a degree.
pub(crate) fn round(x: Xfrm) -> StoredXfrm {
    let mut rot = pptx_derive::round_angle(x.rot).0 % (360 * pptx_derive::ANGLE_UNIT);
    if rot < 0 {
        rot += 360 * pptx_derive::ANGLE_UNIT;
    }
    StoredXfrm {
        x: pptx_derive::round_emu(x.x),
        y: pptx_derive::round_emu(x.y),
        w: pptx_derive::round_emu(x.w),
        h: pptx_derive::round_emu(x.h),
        rot: pptx_derive::Angle(rot),
        flip_h: x.flip_h,
        flip_v: x.flip_v,
    }
}

/// writeTransform writes the wanted slide-space transform by unplacing it into each branch.
pub(crate) fn write_transform(h: &Handle, want: Xfrm) -> Result<()> {
    let e = err_inexpressible();
    if want.w < 0.0 || want.h < 0.0 {
        gostd::bail!(wrap e; "{e}: negative extent");
    }
    let mut stored = Vec::new();
    for i in 0..h.branches() {
        let pm = h.parent_map(i)?;
        let local = pptx_derive::unplace(want, pm)?;
        for v in [local.x, local.y, local.w, local.h] {
            if !storable_emu(v) {
                gostd::bail!(wrap e; "{e}: {} EMU in the group's child space is more than a coordinate holds", format_float(v, 'g', 6, 64));
            }
        }
        stored.push(round(local));
    }
    write_stored_(h, &stored)
}

/// writeStored makes branch i store stored[i], inserting a transform
/// element (schema-ordered, through Handle.Ensure) where the object has
/// none of its own, as a placeholder that inherits its box.
pub(crate) fn write_stored_(h: &Handle, stored: &[StoredXfrm]) -> Result<()> {
    let n = h.branches() as usize;
    let mut paths = Vec::with_capacity(n);
    let mut fresh = vec![false; n];
    // Branches without a transform element, grouped by the element to
    // insert (a branch may be a different kind of object: an ink
    // contentPart's Fallback is a picture).
    let mut parents: BTreeMap<String, (Vec<Option<edit::Path>>, edit::Name)> = BTreeMap::new();
    for (i, fresh) in fresh.iter_mut().enumerate() {
        let elem = h.elem(i as i64);
        let path = xfrm_path(elem)?;
        paths.push(path.clone());
        if h.find_in(i as i64, &path).is_some() {
            continue;
        }
        if elem.local() == "grpSp" {
            return Err(err_group_no_xfrm());
        }
        *fresh = true;
        let mut parent = path;
        let Some(x) = parent.0.pop() else {
            continue; // unreachable: a transform path has a name
        };
        parents
            .entry(x.string())
            .or_insert_with(|| (vec![None; n], x))
            .0[i] = Some(parent);
    }
    for (ps, name) in parents.values() {
        h.ensure_each(ps, name)?;
        let xs: Vec<Option<edit::Path>> = ps
            .iter()
            .zip(&paths)
            .map(|(p, path)| p.as_ref().map(|_| path.clone()))
            .collect();
        for c in [edit::a("off"), edit::a("ext")] {
            h.ensure_each(&xs, &c)?;
        }
    }
    let mut edits = Vec::with_capacity(n);
    for (i, path) in paths.iter().enumerate() {
        edits.push(stored_edits(
            h.find_in(i as i64, path),
            path,
            stored[i],
            fresh[i],
        )?);
    }
    h.apply_each(&edits)
}

/// Move translates the object by (dx, dy) EMU in slide space, applied to
/// the exact stored offset: in each branch the delta is mapped into the
/// parent's child space and rounded to whole EMU there, so a move and its
/// opposite cancel exactly, and repeated nudges never drift. It fails with
/// ErrInexpressible unless every branch then shows the box moved by
/// (dx, dy) in c's form.
pub fn move_(h: &Handle, c: &Codec<Xfrm>, dx: f64, dy: f64) -> Result<()> {
    let nd = err_not_derived();
    let read = (c.read)(h, 0);
    let Some(cur) = read.get() else {
        gostd::bail!(wrap nd; "move: {nd}: {}", read.reason());
    };
    if dx == 0.0 && dy == 0.0 {
        return Ok(());
    }
    let mut stored = Vec::new();
    for i in 0..h.branches() {
        let pm = h.parent_map(i)?;
        let inv = pm.m.invert().ok_or_else(err_inexpressible)?;
        let d = inv.vec(Pt { x: dx, y: dy });
        // The stored transform the box is read from: the object's own, or
        // the one it inherits (inserted on the object, moved).
        let tr = transform_read(h, i);
        if let Some(err) = tr.stored_err {
            if i == 0 {
                gostd::bail!(wrap nd; "move: {nd}: {err}");
            }
            // A branch with no transform at all (a stripped mc:Fallback):
            // it gets the moved box, as a set would give it.
            stored.push(round(pptx_derive::unplace(
                Xfrm {
                    x: cur.x + dx,
                    y: cur.y + dy,
                    ..cur
                },
                pm,
            )?));
            continue;
        }
        if !storable_emu(d.x) || !storable_emu(d.y) {
            let e = err_inexpressible();
            gostd::bail!(wrap e; "{e}: the move is more than a coordinate of the group's child space holds");
        }
        let mut s = tr.stored;
        s.x.0 = s.x.0.wrapping_add(pptx_derive::round_emu(d.x).0);
        s.y.0 = s.y.0.wrapping_add(pptx_derive::round_emu(d.y).0);
        stored.push(s);
    }
    write_stored_(h, &stored)?;
    let mut want = cur;
    want.x += dx;
    want.y += dy;
    check(h, c, &want)
}
