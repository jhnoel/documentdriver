use crate::*;
use gostd::errorf;
use ooxml_tree::Node;

/// StoredXfrm is a transform exactly as stored: offset and extent in whole
/// EMU, rotation in 60000ths of a degree, and flips.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StoredXfrm {
    pub x: EMU,
    pub y: EMU,
    pub w: EMU,
    pub h: EMU,
    pub rot: Angle,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl StoredXfrm {
    /// Float returns the transform for arithmetic, rotation in degrees.
    pub fn float(self) -> geom::GeomBox {
        Xfrm {
            x: self.x.0 as f64,
            y: self.y.0 as f64,
            w: self.w.0 as f64,
            h: self.h.0 as f64,
            rot: self.rot.degrees(),
            flip_h: self.flip_h,
            flip_v: self.flip_v,
        }
    }
}

/// StoredGroupXfrm is a group's stored transform with its child space.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StoredGroupXfrm {
    pub stored_xfrm: StoredXfrm,
    pub ch_x: EMU,
    pub ch_y: EMU,
    pub ch_w: EMU,
    pub ch_h: EMU,
}

impl StoredGroupXfrm {
    /// Float returns the group transform for arithmetic.
    pub fn float(self) -> GroupXfrm {
        GroupXfrm {
            xfrm: self.stored_xfrm.float(),
            ch_x: self.ch_x.0 as f64,
            ch_y: self.ch_y.0 as f64,
            ch_w: self.ch_w.0 as f64,
            ch_h: self.ch_h.0 as f64,
        }
    }
}

/// XfrmElem returns an object's own transform element: a:xfrm in p:spPr or
/// p:grpSpPr, else a direct xfrm child (p:xfrm of a graphic frame, p14:xfrm
/// of a content part). It returns nil when the object stores none.
pub fn xfrm_elem(obj: impl Into<Option<Node>>) -> Option<Node> {
    let obj = obj.into()?;
    if let Some(sp) = child(obj, PML, "spPr").or_else(|| child(obj, PML, "grpSpPr")) {
        return child(sp, DML, "xfrm");
    }
    local_child(obj, "xfrm")
}

/// localChild returns the first child with the given local name.
pub(crate) fn local_child(n: Node, local: &str) -> Option<Node> {
    n.elements_seq().find(|c| c.local() == local)
}

/// ReadXfrm reads a transform element (CT_Transform2D or
/// CT_GroupTransform2D). Offset and extent must be written and be whole
/// numbers; rot, flipH and flipV take their schema defaults (0, false,
/// false) only when not written, and fail when written but unreadable.
pub fn read_xfrm(x: impl Into<Option<Node>>) -> std::result::Result<StoredXfrm, gostd::Error> {
    let Some(x) = x.into() else {
        let e = err_absent();
        return Err(errorf!(wrap e; "transform {e}"));
    };
    let (Some(off), Some(ext)) = (local_child(x, "off"), local_child(x, "ext")) else {
        return Err(errorf!("{} has no a:off or a:ext", x.name()));
    };
    let mut s = StoredXfrm {
        x: attr_emu(off, "x")?,
        y: attr_emu(off, "y")?,
        w: attr_emu(ext, "cx")?,
        h: attr_emu(ext, "cy")?,
        ..Default::default()
    };
    if s.w.0 < 0 || s.h.0 < 0 {
        return Err(errorf!("{} has a negative extent", ext.name()));
    }
    s.rot = defaulted(attr_angle(x, "rot"), Angle(0))?;
    s.flip_h = defaulted(attr_bool(x, "flipH"), false)?;
    s.flip_v = defaulted(attr_bool(x, "flipV"), false)?;
    Ok(s)
}

/// ReadGroupXfrm reads a group's a:xfrm, child offset and extent included.
pub fn read_group_xfrm(
    x: impl Into<Option<Node>>,
) -> std::result::Result<StoredGroupXfrm, gostd::Error> {
    let x = x.into();
    let stored_xfrm = read_xfrm(x)?;
    let (Some(c_off), Some(c_ext)) = (
        x.and_then(|x| local_child(x, "chOff")),
        x.and_then(|x| local_child(x, "chExt")),
    ) else {
        return Err(errorf!("group {} has no a:chOff or a:chExt", elem_name(x)));
    };
    Ok(StoredGroupXfrm {
        stored_xfrm,
        ch_x: attr_emu(c_off, "x")?,
        ch_y: attr_emu(c_off, "y")?,
        ch_w: attr_emu(c_ext, "cx")?,
        ch_h: attr_emu(c_ext, "cy")?,
    })
}

/// Link is one level of an object's inheritance chain: the object itself
/// (FromSlide), then its matching layout and master placeholders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Link {
    pub elem: Option<Node>,
    pub origin: Origin,
}

/// TransformRead is an object's transform as read: the read half shared by
/// the read model and the transform property codec, so the value shown
/// and the value compared on write cannot diverge.
#[derive(Clone, Debug, Default)]
pub struct TransformRead {
    /// Stored is the stored transform in the parent's space, valid when
    /// StoredErr is nil; Origin says which link of the chain it came from.
    pub stored: StoredXfrm,
    pub origin: Origin,
    pub stored_err: Option<gostd::Error>,
    /// Placed is the slide-space transform, valid when both errors are
    /// nil.
    pub placed: Placed,
    pub place_err: Option<gostd::Error>,
}

gostd::sentinel! {
    /// ErrNoTransform is the reason given when neither an object nor its
    /// placeholders store a transform.
    pub fn err_no_transform = "no transform stored on the object or its placeholders"
}

/// ReadTransform reads the transform of the object at chain[0] under the
/// parent map p (pErr set when the parent map could not be derived). An
/// object without a transform element inherits one from the first later
/// link that has one (placeholders); a transform element that is present
/// but unreadable is reported, never skipped.
pub fn read_transform(chain: &[Link], p: Parent, p_err: Option<&gostd::Error>) -> TransformRead {
    let mut r = TransformRead {
        stored_err: Some(err_no_transform()),
        ..Default::default()
    };
    let Some((l, x)) = chain.iter().find_map(|l| Some((l, xfrm_elem(l.elem)?))) else {
        return r;
    };
    r.origin = l.origin.clone();
    match read_xfrm(x) {
        Ok(s) => (r.stored, r.stored_err) = (s, None),
        Err(e) => {
            r.stored_err = Some(e);
            return r;
        }
    }
    if let Some(e) = p_err {
        r.place_err = Some(errorf!(wrap e; "enclosing group: {e}"));
        return r;
    }
    let x = r.stored.float();
    match place(x, p) {
        Ok(placed) => r.placed = placed,
        Err(e) => {
            // The map is known even when it is not a box.
            r.placed.m = x.matrix().then(p.m);
            r.place_err = Some(e);
        }
    }
    r
}

impl TransformRead {
    /// Box returns the slide-space box, or why there is none.
    pub fn box_(&self) -> Val<geom::GeomBox> {
        match self.stored_err.as_ref().or(self.place_err.as_ref()) {
            Some(e) => missing(&e.to_string()),
            None => got(&self.placed.box_, &self.origin),
        }
    }
}
