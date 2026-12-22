use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The group template, trimmed from a PowerPoint-authored deck: the
/// LibreOffice test file sd/qa/unit/data/pptx/group.pptx (MPL-2.0; written
/// by Microsoft Office PowerPoint 16.0000, listed powerpoint_native in
/// $PPTX_CORPUS/manifest.jsonl, sha256 b8aedd7a...16bd), slide1: the p:grpSp
/// "Group 1" (id 2), whose frame PowerPoint wrote with chOff equal to off
/// and chExt equal to ext. Kept: the non-visual properties (cNvPr,
/// cNvGrpSpPr, nvPr) and grpSpPr with its a:xfrm (off, ext, chOff,
/// chExt). Removed: the children; the id, name and the frame's values are
/// set by group.create.
// PORT: the Go variable grpSpTemplate (group.go:26); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn grp_sp_template() -> Vec<u8> {
    todo!()
}

/// ErrInexpressible is returned when an operation's result cannot be
/// stored so that it shows what the operation promises (a child of a
/// skewing group being ungrouped, a group fill a child depends on).
// PORT: the Go variable ErrInexpressible (group.go:31); use a LazyLock or thread_local if building it per call costs.
pub fn err_inexpressible() -> gostd::Error {
    todo!()
}

/// GroupCreate is group.create: the named objects, all in one container
/// (the slide or one group), become the children of a new group, placed
/// where the frontmost of them was. The group's frame encloses the
/// children's boxes (derive.BoundsBox, the group-frame hazard's rule) with
/// chOff and chExt equal to off and ext, so every child keeps its stored
/// transform and its slide-space box exactly; children keep their ids, so
/// glue to them is unchanged.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupCreate {
    pub slide: String,
    pub spec: GroupCreateSpec,
}

impl Op for GroupCreate {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl GroupCreate {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }

    /// apply groups the named objects into a new group with the enclosing frame.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// GroupUngroup is group.ungroup: the group's children move to the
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
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl GroupUngroup {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }

    /// apply dissolves the group, moving its children to the group's
    /// container; every refusal is at the operation's at.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// ungroup dissolves the group, moving its children to the group's container.
    pub(crate) fn ungroup(&self, t: &Tx) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// ungroupable refuses groups whose removal would change what is drawn,
/// which the tool cannot carry over to the children without deciding.
pub(crate) fn ungroupable(g: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// takesGroupFill reports whether an object takes its enclosing group's
/// fill: a group whose own fill is a:grpFill, or any other object with an
/// a:grpFill anywhere (shape fill, text). Children of a nested group refer
/// to that group, not to the one around it.
pub(crate) fn takes_group_fill(o: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// GroupFit is group.fit: the group's frame is recomputed from its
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
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl GroupFit {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }

    /// apply refits the group's frame to its children, leaving a fitting
    /// frame unchanged; every refusal is at the operation's at.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// fit refits the group's frame to its children, leaving a fitting frame unchanged.
    pub(crate) fn fit(&self, t: &Tx) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
