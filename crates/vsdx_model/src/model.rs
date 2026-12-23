use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Kind is an object kind, as pptx names them.
pub type Kind = String;

/// Object kinds: a 2-D shape, a 1-D shape (connector or line), a group,
/// a Foreign shape holding an image (picture) and anything else read
/// only (other: OLE, ink, guides).
pub const SHAPE: &str = "shape";

pub const CONNECTOR: &str = "connector";

pub const GROUP: &str = "group";

pub const PICTURE: &str = "picture";

pub const OTHER: &str = "other";

/// Page is the model of one page or master.
#[derive(Clone, Default)]
pub struct Page {
    /// "page0" or "master2"
    pub id: RefCell<String>,
    pub name: RefCell<String>,
    pub name_u: RefCell<String>,
    pub background: Cell<bool>,
    /// address of the background page, "" when none
    pub back_page: RefCell<String>,
    /// W and H are PageWidth and PageHeight in inches; HasSize false
    /// (and a note) when they are not derived.
    pub w: Cell<f64>,
    pub h: Cell<f64>,
    pub has_size: Cell<bool>,
    /// Orientation is derived from the size: "portrait" when H > W,
    /// "landscape" when W > H, "" when square or not derived.
    /// PrintOrientation is the printer paper orientation,
    /// PrintPageOrientation 1 or 2 from the page sheet or its style chain
    /// (55 corpus documents store it only in StyleSheet 0), "" otherwise.
    /// Pending owner decision 6.
    pub orientation: RefCell<String>,
    pub print_orientation: RefCell<String>,
    pub layers: RefCell<Vec<Layer>>,
    pub objects: RefCell<Vec<Rc<Object>>>,
    pub connections: RefCell<Vec<Connection>>,
    pub hazards: RefCell<Vec<Hazard>>,
    pub notes: RefCell<Vec<vsdx_doc::Note>>,
}

/// Object is one shape.
#[derive(Clone, Default)]
pub struct Object {
    /// address, page0/s5 or page0/s5~2
    pub id: String,
    pub kind: Kind,
    /// the Type attribute as stored
    pub type_: String,
    pub name: String,
    pub name_u: String,
    /// address of the master, "" when none
    pub master: String,
    /// StoredMaster is the address of the master the shape element
    /// itself stores (its Master attribute), "" when it stores none or
    /// the value does not parse: read's storedMaster without the node.
    /// Set by the walk (chunk RM2; field landed by the designer).
    pub stored_master: String,
    pub master_name: String,
    /// the group's address, "" at the top level
    pub parent: String,
    pub box_: RefCell<Option<Rc<geom::GeomBox>>>,
    /// 1-D ends in view space
    pub from: RefCell<Option<Rc<geom::Pt>>>,
    pub to: RefCell<Option<Rc<geom::Pt>>>,
    pub from_glue: RefCell<String>,
    pub to_glue: RefCell<String>,
    /// FromSide and ToSide are the sides of the target's box the points
    /// are on that FromGlue and ToGlue name (side_of), "" for none.
    pub from_side: Cell<&'static str>,
    pub to_side: Cell<&'static str>,
    pub fill: RefCell<Option<Rc<Paint>>>,
    /// Geom is the shape's geometry form when it is a path vsdx writes
    /// (path.Parse on a master-less shape): polyline or curve; ""
    /// otherwise. Points (view points, y down) and Closed are
    /// a polyline's or curve's path.
    pub geom: RefCell<String>,
    pub points: RefCell<Vec<geom::Pt>>,
    pub closed: Cell<bool>,
    pub has_text: Cell<bool>,
    pub shape_id: u32,
    /// Paths, for a polyline or curve of several paths (one Geometry
    /// section each), are all of them in section order; Points and
    /// Closed are then unset. A pointer, as most objects have none
    /// (the Object stays in the 512-byte size class, which
    /// TestBuildPagePeakMemory30000's budget measures). Closed,
    /// HasText and ShapeID sit together, the two booleans first, so
    /// the three fill one 8-byte word, for the same reason.
    pub paths: RefCell<Option<Vec<PathInfo>>>,
    pub line: RefCell<Option<Rc<Line>>>,
    pub shadow: RefCell<Option<Rc<Shadow>>>,
    /// TextBlock is the object's effective text block cells, set on a
    /// shape, group or connector that stores one of them (or whose
    /// master does), and with Options.Draw or Full on one with text;
    /// read shows it only when stored (TextBlockInfo.Local).
    pub text_block: RefCell<Option<Rc<TextBlockInfo>>>,
    /// kind picture: its image, media facts and crop
    pub picture: RefCell<Option<Rc<PictureInfo>>>,
    pub html: RefCell<String>,
    /// plain text, as find matches it
    pub text: RefCell<String>,
    pub props: RefCell<Vec<Prop>>,
    /// Hyperlinks are the object's effective Hyperlink rows, nil when
    /// it has none (a pointer, as Paths, so the Object keeps its size
    /// class).
    pub hyperlinks: RefCell<Option<Vec<vsdx_inherit::Hyperlink>>>,
    /// layer addresses
    pub layers: Vec<String>,
    pub sites: RefCell<Vec<Site>>,
    /// Connects from this shape's non-end cells (Controls.Row_1)
    pub glued: RefCell<Vec<Glued>>,
    pub z: i64,
    /// Origins is shared by the objects of a page with equal origins
    /// (shareOrigins): read it, never write it.
    pub origins: RefCell<Rc<std::collections::BTreeMap<String, vsdx_inherit::Origin>>>,
    /// --detail full: the shape's own stored cells
    pub cells: Vec<RawCell>,
    pub omitted: RefCell<Vec<Omission>>,
    /// Draw is the object's drawing (geometry and placed text), built
    /// only with Options.Draw.
    pub draw: RefCell<Option<Rc<Drawing>>>,
    pub node: Cell<Option<Node>>,
}

/// Paint is a fill: None, or a colour "#RRGGBB" (Hex), solid or, when
/// Pattern is set, the foreground of that pattern (its name from
/// vsd.FillPatternNames, or the stored number) over a background:
/// BgNone when the background is clear, else BgHex ("" when not
/// derived). Unshown marks a fill read leaves out (a gradient, or a
/// FillPattern MS-VSDX does not define; the object's omitted says
/// which) whose foreground Hex the view still draws solid.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Paint {
    pub none: bool,
    pub hex: String,
    pub pattern: RefCell<String>,
    pub bg_none: Cell<bool>,
    pub bg_hex: RefCell<String>,
    pub unshown: Cell<bool>,
}

/// Line is a line: None, or its weight in points, colour and Visio
/// LinePattern number as stored (Dash).
#[derive(Clone, Default)]
pub struct Line {
    pub none: bool,
    pub w: f64,
    pub has_w: bool,
    pub color: String,
    pub dash: String,
    /// Begin and End are a connector's arrowheads at its from and to
    /// ends, nil when the effective arrow is none or not derived.
    pub begin: RefCell<Option<Rc<LineEnd>>>,
    pub end: RefCell<Option<Rc<LineEnd>>>,
}

/// LineEnd is one arrowhead: Arrow is the contract's name (none,
/// triangle, stealth, dot) or the stored index as a string; Size the stored
/// size number when HasSize.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineEnd {
    pub arrow: String,
    pub size: f64,
    pub has_size: bool,
}

/// Shadow is an object's effective shadow: Color "#RRGGBB" (HasColor),
/// Transparency in percent (HasTrans) and Offset [dx, dy] in view
/// points, y down (HasOffset), each left out when not derived.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shadow {
    pub color: String,
    pub has_color: bool,
    pub has_trans: bool,
    pub has_offset: bool,
    pub transparency: f64,
    pub offset: [f64; 2],
}

/// PathInfo is one path of a polyline or curve of several paths: its
/// points in view points, y down, and whether it is closed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathInfo {
    pub points: Vec<geom::Pt>,
    pub closed: bool,
}

/// TextBlockInfo is an object's effective text block: VAlign "top",
/// "middle" or "bottom" (HasVAlign), Margins left, top, right and
/// bottom in points (HasMargins, all four derived), the background
/// (HasBg): BgNone, or BgHex "#RRGGBB" with BgTrans in percent, and the
/// block's place (Box). Local is true when the shape or its master
/// stores one of the cells (a value other than the style sheets').
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBlockInfo {
    pub v_align: String,
    pub has_v_align: bool,
    pub has_margins: bool,
    pub margins: [f64; 4],
    pub has_bg: bool,
    pub bg_none: bool,
    pub bg_hex: String,
    pub bg_trans: f64,
    pub local: bool,
    /// Box is the text block's rectangle on the page, view points y
    /// down, before its rotation (Rot, degrees as an object's rot), its
    /// centre where the block's centre lands (HasBox: the shape or its
    /// master stores a Txt* cell).
    pub box_: Cell<geom::GeomBox>,
    pub has_box: Cell<bool>,
}

/// Prop is one effective shape data row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prop {
    /// page0/s5/prop:Cost
    pub id: String,
    pub label: String,
    /// string, number, boolean, date, duration, currency, fixed_list, variable_list
    pub type_: String,
    /// `String`, `Float`, `Bool`, `Object` {"date": ...}, or `Null` when
    /// a date does not parse
    pub value: gostd::json::Value,
    pub format: String,
    /// the Value cell's U for a number stored with a length unit ("MM"); the value stays in stored inches
    pub unit: String,
    pub hidden: bool,
    /// DataLinked: read only in P2
    pub linked: bool,
    pub origin: vsdx_inherit::Origin,
}

/// Layer is one row of the page's Layer section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    /// page0/layer:Connector
    pub id: String,
    pub name: String,
    /// the row's IX, as LayerMember stores it
    pub index: i64,
    pub visible: bool,
    pub print: bool,
    pub lock: bool,
    /// Color is the layer's colour (#RRGGBB), "" when it has none or
    /// it is not derived; Transparency its transparency in percent
    /// (HasTransparency when ColorTrans is a number).
    pub color: String,
    pub transparency: f64,
    pub has_transparency: bool,
}

/// Connection is one connector's glue as a graph edge: the connector,
/// the shapes its ends are glued to ("" for a free end) and the glue as
/// read shows it (vsd.Glue).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Connection {
    pub connector: String,
    pub from: String,
    pub to: String,
    pub from_glue: String,
    pub to_glue: String,
    /// AtGlue says of the begin and of the end whether it is where its glue
    /// puts it, None when that cannot be derived.
    pub at_glue: [Option<bool>; 2],
}

/// Hazard is a place where the page contradicts itself (contract
/// section 4): stale_connector, dangling_glue,
/// off_page. Reason is the cause of a stale_connector: off_site or
/// whole_shape_glue.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hazard {
    pub kind: String,
    pub at: String,
    pub reason: String,
    pub detail: String,
}

/// Site is a connection point in the view: its 1-based number (the n of
/// Connections.Xn, row IX + 1) and position.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Site {
    pub n: i64,
    pub pt: geom::Pt,
}

/// Glued is one Connect row whose FromCell is not BeginX or EndX (a
/// control handle glued to a shape, 48 in the corpus): the cell as
/// stored and the glue as vsd.Glue shows it. Read only.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Glued {
    pub cell: String,
    pub to: String,
}

/// RawCell is a stored cell as --detail full shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RawCell {
    /// "PinX", "Prop.Cost.Value", "Geometry1.X2"
    pub key: String,
    pub v: String,
    pub u: String,
    pub f: String,
}

/// Omission records a property that is not shown and why.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Omission {
    pub prop: String,
    pub reason: String,
}
