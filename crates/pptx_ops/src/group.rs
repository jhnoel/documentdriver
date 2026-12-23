use crate::*;
use gostd::{Result, bail};
use ooxml_tree::{Kind, Node};
use pptx_derive::EMU;
use pptx_ops_edit as edit;
use pptx_ops_prop as prop;
use std::rc::Rc;

/// The group template, trimmed from a PowerPoint-authored deck: the
/// LibreOffice test file sd/qa/unit/data/pptx/group.pptx (MPL-2.0; written
/// by Microsoft Office PowerPoint 16.0000, listed powerpoint_native in
/// $PPTX_CORPUS/manifest.jsonl, sha256 b8aedd7a...16bd), slide1: the p:grpSp
/// "Group 1" (id 2), whose frame PowerPoint wrote with chOff equal to off
/// and chExt equal to ext. Kept: the non-visual properties (cNvPr,
/// cNvGrpSpPr, nvPr) and grpSpPr with its a:xfrm (off, ext, chOff,
/// chExt). Removed: the children; the id, name and the frame's values are
/// set by object.group.
pub(crate) const GRP_SP_TEMPLATE: &[u8] = include_bytes!("../fragments/grpSp.xml");

/// ErrInexpressible is returned when an operation's result cannot be
/// stored so that it shows what the operation promises (a child of a
/// skewing group being ungrouped, a group fill a child depends on).
pub fn err_inexpressible() -> gostd::Error {
    prop::err_inexpressible()
}

/// GroupCreate is object.group: the named objects, all in one container
/// (the slide or one group), become the children of a new group, placed
/// where the frontmost of them was. The group's frame encloses the
/// children's boxes (derive.BoundsBox, the group_frame hazard's rule) with
/// chOff and chExt equal to off and ext, so every child keeps its stored
/// transform and its slide-space box exactly; children keep their ids, so
/// glue to them is unchanged.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupCreate {
    pub slide: String,
    pub spec: GroupCreateSpec,
}

impl Op for GroupCreate {
    fn name(&self) -> String {
        "object.group".into()
    }

    /// apply groups the named objects into a new group with the enclosing frame.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let part = t.slide_at(&cli::index("at", 0), &self.slide)?;
        let held = t.ws.hold_objects(&part);
        let mut refs = Vec::new();
        let mut hs = Vec::new();
        for (k, id) in self.spec.targets.iter().enumerate() {
            let r = t.resolve_at(&cli::index("at", k as i64), &self.slide, id)?;
            hs.push(t.ws.peek(&r)?);
            refs.push(r);
        }
        for (k, h) in hs.iter().enumerate() {
            for i in 0..h.branches() {
                if takes_group_fill(h.elem(i)) {
                    let e = err_inexpressible();
                    let e = gostd::errorf!(wrap e; "{e}: {} takes its group's fill (a:grpFill), which a new group would change", h.ref_());
                    return Err(refuse_at(&cli::index("at", k as i64), "", e));
                }
            }
        }
        let b = prop::frame_bounds(&hs).map_err(|e| refuse_at("at", "", e))?;
        let g =
            t.ws.group_objects(&part, &refs, GRP_SP_TEMPLATE, &template_ns())
                .map_err(|e| {
                    match e.with_as(|me: &edit::MemberError| (me.index, me.err.clone())) {
                        Some((index, err)) => refuse_at(&cli::index("at", index), "", err),
                        None => refuse_at("at", "", e),
                    }
                })?;
        drop(held);
        t.mark_made(&g, false); // the group only: its children are the input's
        t.bind(&self.spec.alias, &g)?;
        let h = t.ws.target(&g)?;
        let name = match &self.spec.name {
            given if given.set => given.v.clone(),
            _ => numbered_name("Group", &g),
        };
        prop::set(&h, &prop::name(), &name)?;
        let (x, y) = (EMU(b.x0), EMU(b.y0));
        let (w, ht) = (EMU(b.x1.wrapping_sub(b.x0)), EMU(b.y1.wrapping_sub(b.y0)));
        let f = pptx_derive::StoredGroupXfrm {
            stored_xfrm: pptx_derive::StoredXfrm {
                x,
                y,
                w,
                h: ht,
                ..Default::default()
            },
            ch_x: x,
            ch_y: y,
            ch_w: w,
            ch_h: ht,
        };
        prop::set_group_frame(&h, &[f])
    }
}

/// GroupUngroup is object.ungroup: the group's children move to the
/// group's container, at the group's place in the paint order, and the
/// group is removed. Each child's transform is baked into the container's
/// space (derive.Place under the group, derive.Unplace under the
/// container), so it keeps its slide-space box, rotation and flips; ids
/// are unchanged. It fails with ErrInexpressible when a child cannot be
/// expressed (a skewed image) or when removing the group would change
/// what is drawn: a hidden group, group effects or 3D, or a child that
/// takes the group's fill (a:grpFill).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupUngroup {
    pub slide: String,
    pub target: String,
}

impl Op for GroupUngroup {
    fn name(&self) -> String {
        "object.ungroup".into()
    }

    /// apply dissolves the group, moving its children to the group's
    /// container; every refusal is at the operation's at.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        self.ungroup(t).map_err(|e| refuse_at("at", "", e))
    }
}

impl GroupUngroup {
    /// ungroup dissolves the group, moving its children to the group's container.
    pub(crate) fn ungroup(&self, t: &Tx) -> Result<()> {
        let r = t.writable(&self.slide, &self.target)?;
        if t.ws.kind(&r).unwrap_or_default() != "grpSp" {
            bail!("{r} is not a group");
        }
        let gh = t.ws.target(&r)?;
        ungroupable(gh.elem(0)).map_err(|e| gostd::errorf!(wrap e; "{r}: {e}"))?;
        // On an error the container's own space is not derived (a degenerate
        // enclosing group): the children cannot be stated in it.
        let to = gh.parent_map(0).map_err(|err| {
            let e = err_inexpressible();
            gostd::errorf!(wrap e; "{r}: {e}: {err}")
        })?;
        let held = t.ws.hold_objects(&r.part());
        let mut bakes = Vec::new();
        for k in t.ws.children(&r)? {
            let kind = t.ws.kind(&k).unwrap_or_default();
            let ch = t.ws.target(&k)?;
            let (stored, same) = prop::bake(&ch, to)?;
            if same {
                // Already what it would store (an identity group map):
                // nothing written, not even an inherited transform.
                continue;
            }
            if let Some(what) = read_only_kind(&kind) {
                // A read-only child may move with its container, but its
                // own XML is never written.
                let e = err_read_only_object();
                bail!(wrap e; "{e}: {k} is {what}, whose transform ungrouping would rewrite");
            }
            bakes.push((ch, stored));
        }
        for (h, stored) in &bakes {
            prop::write_stored(h, stored)
                .map_err(|e| gostd::errorf!(wrap e; "{}: {e}", h.ref_()))?;
        }
        drop(held);
        t.ws.ungroup(&r)
    }
}

/// ungroupable refuses groups whose removal would change what is drawn,
/// which the tool cannot carry over to the children without deciding.
pub(crate) fn ungroupable(g: Node) -> Result<()> {
    let e = err_inexpressible();
    if let Some(c) = pptx_derive::child(
        pptx_derive::child(g, pptx_derive::PML, "nvGrpSpPr"),
        pptx_derive::PML,
        "cNvPr",
    ) && pptx_derive::attr_bool(c, "hidden").is_ok_and(|v| v)
    {
        bail!(wrap e; "{e}: the group is hidden; ungrouping would show its children");
    }
    if let Some(pr) = pptx_derive::child(g, pptx_derive::PML, "grpSpPr") {
        for name in ["effectLst", "effectDag", "scene3d"] {
            if pptx_derive::child(pr, pptx_derive::DML, name)
                .is_some_and(|el| name != "effectLst" || el.has_elements())
            {
                bail!(wrap e; "{e}: the group has a:{name}, which applies to the group as a whole");
            }
        }
    }
    // A child (or its text) that takes the group's fill.
    let takes = |o: Node| pptx_derive::in_(o, pptx_derive::PML) && takes_group_fill(o);
    for c in g.elements_seq() {
        let found = if pptx_derive::is(c, pptx_derive::MC, "AlternateContent") {
            c.elements_seq().any(|b| b.elements_seq().any(takes))
        } else {
            takes(c)
        };
        if found {
            bail!(wrap e; "{e}: a child takes the group's fill (a:grpFill); ungrouping would change it");
        }
    }
    Ok(())
}

/// takesGroupFill reports whether an object takes its enclosing group's
/// fill: a group whose own fill is a:grpFill, or any other object with an
/// a:grpFill anywhere (shape fill, text). Children of a nested group refer
/// to that group, not to the one around it.
pub(crate) fn takes_group_fill(o: Node) -> bool {
    if pptx_derive::is(o, pptx_derive::PML, "grpSp") {
        return pptx_derive::child(
            pptx_derive::child(o, pptx_derive::PML, "grpSpPr"),
            pptx_derive::DML,
            "grpFill",
        )
        .is_some();
    }
    let mut found = false;
    o.walk(&mut |n| {
        if n.kind() == Kind::ElementNode && pptx_derive::is(n, pptx_derive::DML, "grpFill") {
            found = true;
        }
        !found
    });
    found
}

/// GroupFit is object.fit: the group's frame is recomputed from its
/// children (their bounds in the group's child space become chOff and
/// chExt; off and ext become those bounds' image under the group's
/// current map), so that no child moves (within prop.FitTolerance, the
/// rounding of the frame to whole EMU). Rotation and flips stay. A frame
/// that already fits is left as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupFit {
    pub slide: String,
    pub target: String,
}

impl Op for GroupFit {
    fn name(&self) -> String {
        "object.fit".into()
    }

    /// apply refits the group's frame to its children, leaving a fitting
    /// frame unchanged; every refusal is at the operation's at.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        self.fit(t).map_err(|e| refuse_at("at", "", e))
    }
}

impl GroupFit {
    /// fit refits the group's frame to its children, leaving a fitting frame unchanged.
    pub(crate) fn fit(&self, t: &Tx) -> Result<()> {
        let r = t.writable(&self.slide, &self.target)?;
        if t.ws.kind(&r).unwrap_or_default() != "grpSp" {
            bail!("{r} is not a group");
        }
        let h = t.ws.target(&r)?;
        let (frames, changed) =
            prop::fit_frames(&h).map_err(|e| gostd::errorf!(wrap e; "{r}: {e}"))?;
        if !changed {
            return Ok(());
        }
        prop::set_group_frame(&h, &frames)
    }
}
