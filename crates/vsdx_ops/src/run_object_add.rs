use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// addConnPt is one connection point of a shape: its row index (IX, the
/// point is IX+1) and its local coordinates in inches, y up.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct AddConnPt {
    pub(crate) ix: i64,
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// addLocated is the frame data of one wanted shape: its transform in
/// its parent space, the frame of that space, its stored type, and its
/// connection points in row order, and its element in the page tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AddLocated {
    pub(crate) t: vsdx_place::Transform,
    pub(crate) f: vsdx_place::Frame,
    pub(crate) ok: bool,
    pub(crate) typ: String,
    pub(crate) pts: Vec<AddConnPt>,
    pub(crate) node: Option<Node>,
}

/// addGlue is one parsed glue reference: the target shape's address,
/// its stored ID, and the connection point (1-based) when hasPoint holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AddGlue {
    pub(crate) target: String,
    pub(crate) id: u32,
    pub(crate) point: i64,
    pub(crate) has_point: bool,
}

/// addPage is one page's height and written tree, for placement.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct AddPage {
    pub(crate) height: f64,
    pub(crate) root: Option<Node>,
}

impl ObjectAddSpec {
    /// Run adds one shape or connector and returns its address. It resolves
    /// at through aliases, places the shape with place.Unplace, emits with
    /// emit, inserts through the edit layer, then applies text and fill/line,
    /// and last the hyperlinks and layers (setHyperlinks and
    /// setLayerMembers on the new shape).
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, id_src: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }

    /// runAdd adds the shape or connector of s (everything but its line
    /// ends and shadow, which addExtras writes on the new shape).
    pub(crate) fn run_add(&self, ws: &vsdx_edit::Workspace, aliases: &std::collections::BTreeMap<String, String>, units: &str, id_src: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// addAddr resolves one address field through aliases: a $name becomes
/// the address an earlier op named, with any suffix that may follow
/// it, anything else is kept.
pub(crate) fn add_addr(raw: &str, aliases: &std::collections::BTreeMap<String, String>, field: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// addMaster resolves one master reference to its stored ID: a master
/// address (master2) or the name read shows it under.
pub(crate) fn add_master(d: &vsdx_doc::Document, raw: &str) -> std::result::Result<(u32, vsdx_doc::MasterEntry), gostd::Error> {
    todo!()
}

/// addMasterIs1D reports whether the master's top shape is 1-D: it
/// stores a BeginX cell, so its placement is its ends, not a box.
pub(crate) fn add_master_is1_d(r: &vsdx_inherit::Resolver, master_id: u32) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// addMasterTopShape returns the top shape element of the master's
/// contents: the first Shape of its Shapes, as the 2-D instance
/// writer and the 1-D instance writer both start from. It allocates
/// in proportion to the master, never to the page.
pub(crate) fn add_master_top_shape(d: &vsdx_doc::Document, master_id: u32) -> std::result::Result<Node, gostd::Error> {
    todo!()
}

/// addMasterLoc returns the LocPin fractions of the master's top shape
/// and refuses a 1-D top, whose transform is its ends, not a box.
pub(crate) fn add_master_loc(r: &vsdx_inherit::Resolver, master_id: u32) -> std::result::Result<(f64, f64), gostd::Error> {
    todo!()
}

/// addNumberCell reads the effective number of one shape-level cell into dst.
pub(crate) fn add_number_cell(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>, name: &str, dst: &mut f64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// addLoadPage reads one page's height in inches and its written PageContents.
pub(crate) fn add_load_page(ws: &vsdx_edit::Workspace, r: &vsdx_inherit::Resolver, container: u32, dup: i64) -> std::result::Result<AddPage, gostd::Error> {
    todo!()
}

/// addPageHeight reads a page sheet's PageHeight through the resolver.
pub(crate) fn add_page_height(r: &vsdx_inherit::Resolver, sheet_node: impl Into<Option<Node>>) -> std::result::Result<f64, gostd::Error> {
    todo!()
}

/// addParseGlue parses one glue reference into its target and point.
pub(crate) fn add_parse_glue(raw: &str, aliases: &std::collections::BTreeMap<String, String>, page_addr: &str, container: u32, dup: i64, field: &str) -> std::result::Result<AddGlue, gostd::Error> {
    todo!()
}

/// addShapesChild returns the first Shapes element child of node.
pub(crate) fn add_shapes_child(node: Node) -> Option<Node> {
    todo!()
}

/// addHead builds the resolver shape of one page shape element.
pub(crate) fn add_head(node: impl Into<Option<Node>>, master: u32, has: bool) -> Rc<vsdx_inherit::Shape> {
    todo!()
}

/// addTransform reads the effective transform of one shape.
pub(crate) fn add_transform(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>) -> Option<vsdx_place::Transform> {
    todo!()
}

/// addPoints reads the effective connection points of one shape.
pub(crate) fn add_points(r: &vsdx_inherit::Resolver, h: Option<&vsdx_inherit::Shape>) -> Vec<AddConnPt> {
    todo!()
}

/// addLocate walks the page and returns the frame data of wanted shapes.
pub(crate) fn add_locate(root: Node, page_addr: &str, wanted: &std::collections::BTreeMap<String, bool>, r: &vsdx_inherit::Resolver) -> std::collections::BTreeMap<String, AddLocated> {
    todo!()
}

/// addViewToParent maps a view point (points, y down) to parent inches.
pub(crate) fn add_view_to_parent(f: vsdx_place::Frame, view: geom::Pt, height: f64) -> Option<(f64, f64)> {
    todo!()
}

/// addParentFrame returns the frame of a parent group or the page frame.
pub(crate) fn add_parent_frame(parent: &str, located: &std::collections::BTreeMap<String, AddLocated>) -> std::result::Result<vsdx_place::Frame, gostd::Error> {
    todo!()
}

impl ObjectAddSpec {
    /// addShape adds a master-less or master shape.
    pub(crate) fn add_shape(&self, ws: &vsdx_edit::Workspace, r: &vsdx_inherit::Resolver, d: &vsdx_doc::Document, pg: &AddPage, page_addr: &str, parent: &str, scale: f64, master_id: u32, master_entry: &vsdx_doc::MasterEntry, loc_x: f64, loc_y: f64) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// addPlannedTransform places one box or pin with Unplace or the pin map.
pub(crate) fn add_planned_transform(s: &ObjectAddSpec, frame: vsdx_place::Frame, height: f64, loc_x: f64, loc_y: f64, scale: f64, field: &str) -> std::result::Result<vsdx_place::Transform, gostd::Error> {
    todo!()
}

/// addFinite reports whether every value is finite.
pub(crate) fn add_finite(v: &[f64]) -> bool {
    todo!()
}

/// addPinTransform maps a centre pin of a master-less shape with a 1x1
/// inch size in the page frame.
pub(crate) fn add_pin_transform(pin: &[f64], scale: f64, height: f64) -> std::result::Result<vsdx_place::Transform, gostd::Error> {
    todo!()
}

/// addPinFrame maps a centre pin of a master instance in a group frame.
pub(crate) fn add_pin_frame(pin: &[f64], scale: f64, height: f64, frame: vsdx_place::Frame, loc_x: f64, loc_y: f64) -> std::result::Result<vsdx_place::Transform, gostd::Error> {
    todo!()
}

/// addMasterShape builds the XML of one master instance.
pub(crate) fn add_master_shape(_arg0: &vsdx_edit::Workspace, d: &vsdx_doc::Document, _arg2: &vsdx_inherit::Resolver, new_id: u32, master_id: u32, entry: &vsdx_doc::MasterEntry, s: &ObjectAddSpec, frame: vsdx_place::Frame, height: f64, loc_x: f64, loc_y: f64, scale: f64) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// addInstanceFrag writes one master instance and its nested instances.
pub(crate) fn add_instance_frag(top_shape: Node, _arg1: &vsdx_doc::Document, new_id: u32, master_id: u32, name: &str, tr: &vsdx_place::Transform, has_size: bool) -> Vec<u8> {
    todo!()
}

/// addInstanceShape writes one instance shape element for a master shape.
pub(crate) fn add_instance_shape(b: &mut String, master_node: Node, next: &mut u32, master_id: u32, name: &str, tr: &vsdx_place::Transform, has_size: bool, is_top: bool) {
    todo!()
}

impl ObjectAddSpec {
    /// addMasterConnector adds an instance of a 1-D master (chunk
    /// CC3): its ends are from/to or from_glue/to_glue as for a
    /// master-less connector, its transform is the master's CC1
    /// evaluable cells re-evaluated over those ends and materialised
    /// as F="Inh", its Geometry is CC2's straight line, and it
    /// reports stale-values "<address> route" when the master is a
    /// dynamic connector, so apply sets RecalcDocument. A point
    /// with a glue places the end at the point and glues it, and
    /// reports stale-connector when the point is off the glue site,
    /// as object.set does since CC10.
    pub(crate) fn add_master_connector(&self, ws: &vsdx_edit::Workspace, aliases: &std::collections::BTreeMap<String, String>, r: &vsdx_inherit::Resolver, d: &vsdx_doc::Document, pg: &AddPage, page_addr: &str, parent: &str, container: u32, dup: i64, scale: f64, master_id: u32, entry: &vsdx_doc::MasterEntry) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// addTargetCentre returns the view point of the centre (the
/// LocPin site) of the glue target g, or the zero point when it
/// cannot be read: the direction cue for a whole-glue end whose
/// other end is itself whole glue.
pub(crate) fn add_target_centre(located: &std::collections::BTreeMap<String, AddLocated>, g: &AddGlue, height: f64) -> geom::Pt {
    todo!()
}

/// addMasterConnectorFrag writes the fragment of one 1-D master
/// instance: the top shape with Master (and MasterShape on its
/// nested instances, as addInstanceShape writes them), named name,
/// and a Geometry section with CC2's straight line: MoveTo (0,
/// yb) and LineTo (Width, ye), at Height/2 in the line family and
/// at LocPinY+(BeginY-PinY) and LocPinY+(EndY-PinY) in the dynamic
/// family. The ends, triggers and transform cells are written
/// after the insert by SetConnectorEnds, writeTriggerGlue and
/// materialiseTransform, so this allocates in proportion to the
/// fragment and the master's nested shapes only.
pub(crate) fn add_master_connector_frag(top_shape: Node, new_id: u32, master_id: u32, name: &str, line: bool, tr: EndOfConnector, begin_y: f64, end_y: f64) -> Vec<u8> {
    todo!()
}

impl ObjectAddSpec {
    /// addConnector adds a master-less straight connector.
    pub(crate) fn add_connector(&self, ws: &vsdx_edit::Workspace, aliases: &std::collections::BTreeMap<String, String>, r: &vsdx_inherit::Resolver, pg: &AddPage, page_addr: &str, parent: &str, container: u32, dup: i64, scale: f64) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// addWholeGlue refuses whole-shape glue on a master-less connector.
pub(crate) fn add_whole_glue(field: &str, raw: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// addEndView returns one connector end as a view point in points.
/// A point with a glue is the point (the glue is validated); a
/// glue without a point is the site.
pub(crate) fn add_end_view(point: &[f64], glued: bool, g: &AddGlue, located: &std::collections::BTreeMap<String, AddLocated>, field: &str, glue_field: &str, height: f64, scale: f64) -> std::result::Result<geom::Pt, gostd::Error> {
    todo!()
}

/// addSiteView returns the view point of glue g's connection point
/// in located, refusing a missing target or point at glueField.
pub(crate) fn add_site_view(g: &AddGlue, located: &std::collections::BTreeMap<String, AddLocated>, glue_field: &str, height: f64) -> std::result::Result<geom::Pt, gostd::Error> {
    todo!()
}

/// addNamedConnector writes Name attributes into one connector fragment.
pub(crate) fn add_named_connector(frag: &[u8], name: &str) -> Vec<u8> {
    todo!()
}

/// addText writes the HTML of one new shape through emit (in the
/// canonical row form, emit.CanonicalTextXML) and SetText.
pub(crate) fn add_text(ws: &vsdx_edit::Workspace, addr: &str, html: Option<&String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// addPaint writes fill and line overrides not already in the fragment
/// (a pattern fill is never in it).
pub(crate) fn add_paint(ws: &vsdx_edit::Workspace, addr: &str, s: &ObjectAddSpec, emitted: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}
