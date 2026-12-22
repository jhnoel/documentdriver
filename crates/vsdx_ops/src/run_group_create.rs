use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// minGroupInches is the smallest side a new group is given (a group of
/// shapes that all lie on one line would otherwise have no width or
/// height to scale its children by).
pub(crate) const MIN_GROUP_INCHES: f64 = 0.01;

/// groupMember is one shape group.create wraps: its address, its loaded
/// sheet and its transform in the container's space.
#[derive(Clone)]
pub(crate) struct GroupMember {
    pub(crate) addr: String,
    pub(crate) st: Rc<StyleShape>,
    pub(crate) one_d: bool,
}

impl GroupCreateSpec {
    /// Run implements group.create: it wraps the shapes at At (resolved
    /// through aliases), all of one container, in a new group, as Visio's
    /// Group command writes one: a Shape of Type Group with LineStyle,
    /// FillStyle and TextStyle 3, its PinX and PinY at the centre of the
    /// shapes' bounding box in the container (the corners of each 2-D
    /// shape's box and each 1-D shape's ends), Width and Height that box's
    /// size (at least minGroupInches), LocPinX Width*0.5 and LocPinY
    /// Height*0.5, no rotation or flip, ResizeMode 0, no geometry. The
    /// group stands where the frontmost shape stood; the shapes move into
    /// it in paint order and keep their IDs. Each shape's place is
    /// rewritten into the group's space: a 2-D shape's PinX, PinY, Width
    /// and Height, a 1-D shape's BeginX, BeginY, EndX and EndY, with
    /// Visio's formulas Sheet.<group>!Width*k and Sheet.<group>!Height*k
    /// (so resizing the group scales them, in Visio and in object.set),
    /// except a cell whose formula vsdx does not evaluate (a glued end, a
    /// connector's (BeginX+EndX)/2 pin), whose value is moved and formula
    /// kept. Changed: the group, then the shapes. The alias names the
    /// group.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// groupFragment is the new group's Shape element, without its ID:
/// Visio's cells for a group whose centre is (pinX, pinY) in its
/// container, w by h inches, with LocPin (locX, locY), all stored
/// values, and an empty Shapes.
pub(crate) fn group_fragment(name: Option<&String>, pin_x: &str, pin_y: &str, w: &str, h: &str, loc_x: &str, loc_y: &str) -> Vec<u8> {
    todo!()
}

/// groupMemberCells returns the cells that put member m in the group
/// whose lower-left corner is (x0, y0) in the container and whose size
/// is w by h inches (sheetRef "Sheet.<id>!"): each place cell moved by
/// the corner, with Visio's Sheet.<id>!Width*k or Height*k formula
/// where the cell's formula is a constant (or none), else its value
/// moved and its formula kept (an inherited one as F="Inh"). With
/// corner, the group's exact lower-left corner as stored decimals
/// (groupOrigin), a moved cell is its stored value minus the corner in
/// exact decimal arithmetic and an unmoved one keeps its stored value,
/// so ungrouping gives the stored values back byte for byte; a value
/// that is not a plain decimal falls back to floats.
pub(crate) fn group_member_cells(m: &GroupMember, x0: f64, y0: f64, w: f64, h: f64, sheet_ref: &str, corner: Option<&[String; 2]>) -> Vec<vsdx_edit::EditCell> {
    todo!()
}

/// storedUnit returns the U of the effective cell name of st, when it
/// has one.
pub(crate) fn stored_unit(st: &StyleShape, name: &str) -> Option<String> {
    todo!()
}

/// groupScaleFormula parses Visio's group-relative formula
/// Sheet.<id>!Width*k or Sheet.<id>!Height*k (spaces and case as Visio
/// reads them): the side ("Width" or "Height") and k, for a group of
/// stored ID id.
pub(crate) fn group_scale_formula(f: &str, id: u32) -> Option<(String, f64)> {
    todo!()
}
