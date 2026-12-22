use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Site is a connection site in slide space.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Site {
    pub index: i64,
    pub pt: geom::Pt,
    /// Ang is the site's outward direction in degrees, in slide space.
    pub ang: f64,
}

gostd::sentinel! {
    /// ErrNoSiteTable is returned for presets outside the connection-site table.
    pub fn err_no_site_table = "preset not in the connection-site table"
}

/// PresetSites returns the connection sites of preset prst with adjust
/// values adj, for an object whose local box is w x h and whose local
/// coordinates map to slide space through m. Site indices follow the order
/// of the preset's cxnLst in ECMA-376 presetShapeDefinitions.xml.
pub fn preset_sites(prst: &str, adj: &[Adjust], w: f64, h: f64, m: geom::Affine) -> std::result::Result<Vec<Site>, gostd::Error> {
    todo!()
}

/// CustomGeom is an a:custGeom as written (ReadCustomGeom): adjust and
/// guide formulas, adjust handles, connection sites, the text rectangle
/// and paths.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomGeom {
    pub av: Vec<Adjust>,
    pub gd: Vec<Adjust>,
    pub ah: Vec<Handle>,
    /// ang, x, y
    pub cxn: Vec<[String; 3]>,
    /// l, t, r, b; nil when absent
    pub rect: Option<[String; 4]>,
    pub paths: Vec<CustomPath>,
    /// Which optional lists are written (present, even if empty).
    pub has_av: bool,
    pub has_gd: bool,
    pub has_ah: bool,
    pub has_cxn: bool,
    pub has_path_lst: bool,
}

/// CustomPath is one a:path of a custGeom.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomPath {
    /// path coordinate space; "" means the shape's extent
    pub w: String,
    pub h: String,
    /// fill attribute as written, "" if absent
    pub fill: String,
    /// stroke attribute as written, "" if absent
    pub stroke: String,
    pub cmds: Vec<CustomCmd>,
}

/// CustomCmd is one path command: its local name and attribute or point
/// references. For arcTo, Pts is empty and Arc holds wR, hR, stAng, swAng.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomCmd {
    pub op: String,
    pub pts: Vec<[String; 2]>,
    pub arc: [String; 4],
}

impl CustomGeom {
    /// guides builds evaluated guides from the custom geometry's adjusts.
    pub(crate) fn guides(&self, w: f64, h: f64) -> std::result::Result<Guides, gostd::Error> {
        todo!()
    }
}

/// CustomSites returns the connection sites of a custom geometry. Sites are
/// positioned in the shape's own coordinates, so path coordinate spaces do
/// not apply.
pub fn custom_sites(c: &CustomGeom, w: f64, h: f64, m: geom::Affine) -> std::result::Result<Vec<Site>, gostd::Error> {
    todo!()
}

/// sites positions connection sites from guide definitions.
pub(crate) fn sites(g: &Guides, defs: &[CxnDef], m: geom::Affine) -> std::result::Result<Vec<Site>, gostd::Error> {
    todo!()
}

gostd::sentinel! {
    /// ErrArc is returned when a path uses arcTo, which the SVG path subset
    /// (M L H V C Q Z) cannot express one-to-one.
    pub fn err_arc = "path uses arcTo, which the M L H V C Q Z subset cannot express"
}

/// CustomPathSVG renders a custom geometry's paths as one SVG path string.
/// Coordinates are the shape's local coordinates (each path's own space
/// w, h scaled onto the shape's extent w x h), multiplied by kx and ky; a
/// caller passes the ratio of the slide-space box to the stored extent to
/// get coordinates relative to the box. It fails with ErrArc for arcTo and
/// for unknown commands.
pub fn custom_path_svg(c: &CustomGeom, w: f64, h: f64, kx: f64, ky: f64, num: &mut dyn FnMut(f64) -> String) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// Connector is a connector's geometry in slide space.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Connector {
    pub from: geom::Pt,
    pub to: geom::Pt,
    /// First is the direction of the first segment, "h" or "v", for elbow
    /// connectors (bentConnector2-5); "" otherwise.
    pub first: String,
    /// Elbows are the interior vertices of an elbow connector's path.
    pub elbows: Vec<geom::Pt>,
    /// Curve is the path of a curved connector as cubic segments: start,
    /// then three points per segment. Nil otherwise.
    pub curve: Vec<geom::Pt>,
}

gostd::sentinel! {
    /// ErrNotConnector is returned for geometries outside the connector table.
    pub fn err_not_connector = "geometry is not a tabulated connector preset"
}

/// ConnectorGeom evaluates a connector preset (line, straightConnector1,
/// bentConnector2-5, curvedConnector2-5) for a local w x h box mapped to
/// slide space by m. Endpoints are the path's first and last points.
pub fn connector_geom(prst: &str, adj: &[Adjust], w: f64, h: f64, m: geom::Affine) -> std::result::Result<Connector, gostd::Error> {
    todo!()
}

/// ConnectorXfrm inverts ConnectorGeom's endpoints: it returns the stored
/// transform, in the parent's child space and before rounding, whose
/// connector path runs from `from` to `to` in slide space under parent p.
/// Every tabulated connector path starts at its local box's top-left and
/// ends at its bottom-right, so the box, rotation and flips are all that
/// place the endpoints.
///
/// first is the wanted direction of an elbow connector's first segment in
/// slide space, "h" or "v" ("" for straight and curved connectors, which
/// do not care). cur is the existing stored transform, nil for a new
/// connector. When cur's rotation and flips still express the endpoints
/// (and first), they are kept and only the box changes. Otherwise the
/// rotation is 0, or 90 degrees when first is "v", with the flips the
/// endpoints need. Under a rotated group the rotation is chosen so that
/// first holds in slide space. It fails with ErrInexpressible when the
/// parent map is singular or when no such rotation gives first.
pub fn connector_xfrm(from: geom::Pt, to: geom::Pt, first: &str, cur: Option<&geom::GeomBox>, p: Parent) -> std::result::Result<geom::GeomBox, gostd::Error> {
    todo!()
}

/// IsConnectorPreset reports whether prst is a tabulated connector preset.
pub fn is_connector_preset(prst: &str) -> bool {
    todo!()
}
