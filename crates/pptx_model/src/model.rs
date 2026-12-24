use ooxml_tree::Node;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// EMUPerPoint is the number of EMU in one point.
pub const EMU_PER_POINT: i64 = 12700;

/// Kind is an object kind.
pub type Kind = String;

/// Object kinds.
pub const SHAPE: &str = "shape";

pub const CONNECTOR: &str = "connector";

pub const GROUP: &str = "group";

pub const PICTURE: &str = "picture";

pub const OTHER: &str = "other";

/// Origin labels where an inherited value came from.
pub type Origin = pptx_derive::Origin;

/// Origins.
pub const FROM_SLIDE: &str = "slide";

pub const FROM_LAYOUT: &str = "layout";

pub const FROM_MASTER: &str = "master";

pub const FROM_THEME: &str = "theme";

/// the object's p:style, through the theme's format scheme
pub const FROM_STYLE: &str = "style";

/// presentation defaultTextStyle
pub const FROM_PRES: &str = "presentation";

/// a:grpFill: the enclosing group's fill
pub const FROM_GROUP: &str = "group";

/// the schema default of an attribute (ECMA-376)
pub const FROM_SPEC_DFLT: &str = "spec";

/// Omission records a property that is not shown and why.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Omission {
    pub prop: String,
    /// shared by the objects it holds for
    pub reason: Rc<str>,
}

/// Slide is the read model of one slide.
#[derive(Clone, Default)]
pub struct Slide {
    /// Part is the slide's part name, e.g. /ppt/slides/slide3.xml.
    pub part: String,
    /// Name is the short form used in addresses, e.g. slide3.
    pub name: String,
    /// Size is the slide size in EMU (p:sldSz).
    pub w: f64,
    pub h: f64,
    /// Colors are the resolved scheme colours by name, after the slide's
    /// colour map: dk1, lt1, dk2, lt2, accent1-6, hlink, folHlink, and the
    /// mapped names bg1, tx1, bg2, tx2.
    pub colors: RefCell<std::collections::BTreeMap<String, String>>,
    /// Fonts are the theme fonts by reference: +mj-lt, +mn-lt, +mj-ea, ...
    pub fonts: RefCell<std::collections::BTreeMap<String, String>>,
    /// Objects are every object in document order (paint order), groups
    /// before their children.
    pub objects: RefCell<Vec<Rc<Object>>>,
    /// Hazards are the contradictions found on read.
    pub hazards: RefCell<Vec<Hazard>>,
    /// Omitted lists slide-level omissions.
    pub omitted: RefCell<Vec<Omission>>,
}

/// Hazard is a place where the file contradicts itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hazard {
    /// stale_connector, dangling_glue, group_frame (text_overflow and
    /// stale_picture are apply's)
    pub kind: String,
    /// the object it concerns
    pub at: String,
    /// the cause, for a kind with several: off_site or site_not_derived of
    /// a stale_connector
    pub reason: String,
    pub detail: String,
}

/// Object is one DrawingML object on a slide.
#[derive(Clone, Default)]
pub struct Object {
    /// ID is the short id within the slide: s17, or s17~2 for the second
    /// object with id 17 in document order.
    pub id: String,
    /// RawID is the cNvPr id attribute as written.
    pub raw_id: String,
    pub name: String,
    pub kind: Kind,
    /// Type refines Other: table, chart, smartart, ole, ink, media,
    /// graphicFrame, contentPart, unknown.
    pub type_: String,
    /// Z is the paint order on the slide, 0 first.
    pub z: i64,
    /// Parent is the id of the enclosing group, "" at the top level.
    pub parent: String,
    /// Hidden is cNvPr hidden="1".
    pub hidden: bool,
    /// Descr and Title are cNvPr's alternative text (descr) and title, ""
    /// when absent.
    pub descr: String,
    pub title: String,
    /// TxBox is a shape's cNvSpPr txBox="1": PowerPoint's text box, whose
    /// text the user types without first creating a shape.
    pub tx_box: bool,
    /// Ph is the placeholder reference, if any.
    pub ph: Option<Rc<Placeholder>>,
    /// Stored is the object's own transform in its parent's space, in EMU,
    /// with its origin (FromSlide unless inherited). Nil if none applies.
    pub stored: Option<Rc<geom::GeomBox>>,
    /// Group is a group's stored transform including its child space.
    pub group: RefCell<Option<Rc<pptx_derive::GroupXfrm>>>,
    /// Box is the slide-space transform. Nil when it cannot be derived.
    pub box_: Option<Rc<geom::GeomBox>>,
    /// M maps local coordinates (0..w, 0..h of Stored's extent) to slide
    /// space. Valid when Box is not nil.
    pub m: geom::Affine,
    pub geom: RefCell<Option<Rc<Geometry>>>,
    pub fill: Option<Rc<pptx_derive::Fill>>,
    pub line: Option<Rc<pptx_derive::Line>>,
    pub text: RefCell<Option<Rc<Text>>>,
    pub conn: RefCell<Option<Rc<Conn>>>,
    pub sites: RefCell<Vec<pptx_derive::Site>>,
    /// picture: target part of the blip
    pub image: RefCell<String>,
    pub pic: RefCell<Option<Rc<PicProps>>>,
    /// Table is a table frame's grid; nil on other objects.
    pub table: RefCell<Option<Rc<Table>>>,
    pub origin: RefCell<std::collections::BTreeMap<String, pptx_derive::Origin>>,
    /// Props are additional modelled values for --detail full, such as the
    /// resolved text defaults per level.
    pub props: RefCell<Vec<Prop>>,
    pub omitted: RefCell<Vec<Omission>>,
    /// node is the object's element in the slide part (in the projected
    /// mc:AlternateContent branch); source is the element whose bytes
    /// `pptx xml` prints: node, or the enclosing mc:AlternateContent when
    /// the object sits in one. Neither is exported: the read model never
    /// hands out mutable XML.
    pub(crate) node: Option<Node>,
    pub(crate) source: Option<Node>,
}

impl Object {
    /// side returns the side of the object's box that pt, one of its
    /// connection sites, is on (geom::side), "" for none.
    pub fn side(&self, pt: geom::Pt) -> &'static str {
        let on = self.box_.as_deref().and_then(|b| geom::side(b, pt));
        on.map_or("", |(side, _)| side)
    }

    /// off_page returns the reason and the detail of the off_page hazard of
    /// the object on a slide of w by h EMU. A member of a group has none:
    /// its group stands for it.
    pub fn off_page(&self, w: f64, h: f64) -> Option<(&'static str, String)> {
        let b = self.box_.as_deref().filter(|_| self.parent.is_empty())?;
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let reason = pptx_derive::off_page(*b, w, h)?;
        let [x, y, bw, bh, w, h] = [b.x, b.y, b.w, b.h, w, h]
            .map(|v| pptx_derive::format_num(v / crate::EMU_PER_POINT as f64));
        let how = if reason == "outside" {
            "lies outside"
        } else {
            "extends past the edge of"
        };
        Some((
            reason,
            format!("box [{x},{y},{bw},{bh}] pt {how} the slide [0,0,{w},{h}]"),
        ))
    }

    /// XML returns the exact current bytes of the object's source: its element,
    /// or the whole enclosing mc:AlternateContent when it sits in one. The
    /// slice is a copy.
    pub fn xml(&self) -> Vec<u8> {
        self.source.map(Node::bytes).unwrap_or_default()
    }

    /// ElementXML returns the exact current bytes of the object's element in
    /// the projected mc:AlternateContent branch. The slice is a copy.
    pub fn element_xml(&self) -> Vec<u8> {
        self.node.map(Node::bytes).unwrap_or_default()
    }
}

/// Placeholder is a p:ph reference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Placeholder {
    /// as written; "" means the schema default (obj)
    pub type_: String,
    /// as written; "" if absent
    pub idx: String,
}

/// Prop is one extra modelled value with its origin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Prop {
    pub key: String,
    /// An inherited value is the same for many objects and can be long, so an
    /// attribute stays borrowed from its document.
    pub value: Cow<'static, str>,
    pub origin: pptx_derive::Origin,
}

/// Geometry is a preset with adjust values, or a custom path.
#[derive(Clone, Default)]
pub struct Geometry {
    /// "" for custGeom
    pub preset: String,
    pub adj: Vec<pptx_derive::Adjust>,
    /// Path is the custom geometry as an SVG path subset (M L C Q Z) in EMU
    /// relative to the slide-space box's top-left corner, before rotation
    /// and flips (the shape's local coordinates scaled by any enclosing
    /// groups). "" if not expressible.
    pub path: String,
    /// Paths are the custom geometry's a:path elements one by one, with
    /// their fill and stroke modes, in the same units as Path; nil when
    /// Path is not expressible.
    pub paths: Vec<pptx_derive::ShownPath>,
    /// Parts are the custom geometry's other lists (adjust values,
    /// guides, handles, sites, text rectangle) as --detail full shows
    /// them; nil when they cannot be shown.
    pub parts: Option<Rc<pptx_derive::ShownCustom>>,
    pub custom: bool,
}

/// Color is a colour as written plus its approximate displayed value.
pub type Color = pptx_derive::ShownColor;

/// Fill is a shape fill.
pub type Fill = pptx_derive::Fill;

/// Line is a shape outline. Nil fields were not derived.
pub type Line = pptx_derive::Line;

/// Arrow is a line end.
pub type Arrow = pptx_derive::Arrow;

/// Text is a text body.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    pub html: String,
    /// The plain text, as find gives it and text.replace searches it.
    pub plain: String,
    /// Insets are lIns, tIns, rIns, bIns in EMU; nil where not derived.
    pub insets: [Option<f64>; 4],
    pub anchor: Cow<'static, str>,
    pub wrap: Cow<'static, str>,
    /// Attrs are the stored values of every a:bodyPr attribute of
    /// derive.BodyAttrs (the insets, anchor and wrap included), "" where
    /// not derived, and Autofit the autofit choice; the views show them
    /// through show.BodyJSON, as the body codec does.
    pub attrs: std::collections::BTreeMap<String, Cow<'static, str>>,
    pub autofit: pptx_derive::Autofit,
    /// The smallest font size of the text, in points: None for a text
    /// without characters, and where the size of a part of it is not known.
    pub min_size: Option<f64>,
    /// Levels lists the paragraph levels used (1-based), for which Props
    /// carry resolved defaults.
    pub levels: Vec<i64>,
}

/// Table is a table frame's grid as read shows it. A part that cannot be
/// read is nil, with the reason in the object's omissions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// Cols and Rows are the grid column widths and row heights, in EMU.
    pub cols: Option<Vec<f64>>,
    pub rows: Option<Vec<f64>>,
    /// Cells are the cells of each row, one per grid column.
    pub cells: Option<Vec<Vec<ModelCell>>>,
}

/// Cell is one table cell. A cell another cell's span covers is Merged
/// and shows nothing else.
///
/// (Go: `Cell`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModelCell {
    pub merged: bool,
    /// HTML is the cell's text body in the text grammar; meaningful when
    /// HasText (a cell without an a:txBody has none).
    pub html: String,
    pub has_text: bool,
    /// ColSpan and RowSpan are the grid columns and rows the cell spans.
    pub col_span: i64,
    pub row_span: i64,
}

/// PicProps is what a p:pic shows beyond its image part (Object.Image):
/// the SVG it carries, the facts of both media parts, its crop, fill mode
/// and locks. Fields are nil or empty where the file does not say, with
/// the reason in the object's omissions where it is unreadable.
#[derive(Clone, Default)]
pub struct PicProps {
    /// SVG is the target part of the blip's SVG extension (asvg:svgBlip),
    /// whose raster fallback is Object.Image.
    pub svg: String,
    /// Media and SVGMedia are the facts of the image and SVG parts.
    pub media: Option<Rc<MediaFacts>>,
    pub svg_media: Option<Rc<MediaFacts>>,
    /// Fill is the blip fill: crop, fit and fill rectangle; nil when it
    /// is not read.
    pub fill: Option<Rc<pptx_derive::PicFill>>,
    /// Locks are the a:picLocks flags that are set, sorted by name.
    pub locks: Vec<String>,
}

/// MediaFacts are what the package says of a media part: its content type
/// and what its bytes give.
pub struct MediaFacts {
    pub type_: String,
    pub media: Rc<pptx_derive::Media>,
    pub sum: Sum,
}

/// Sum is where the SHA-256 of a media part comes from. Only a view that
/// shows it needs it, and hashing is most of the cost of reading a picture.
pub enum Sum {
    Known(String),
    Of(Rc<opc::Part>),
}

impl MediaFacts {
    /// sha256 returns the SHA-256 of the part's bytes, in hex.
    pub fn sha256(&self) -> gostd::Result<String> {
        match &self.sum {
            Sum::Known(sum) => Ok(sum.clone()),
            Sum::Of(part) => Ok(gostd::hex::encode_to_string(&part.digest()?.0)),
        }
    }
}

/// Conn is a connector's derived geometry and glue.
#[derive(Clone, Default)]
pub struct Conn {
    pub from: geom::Pt,
    pub to: geom::Pt,
    pub first: RefCell<String>,
    pub elbows: Vec<geom::Pt>,
    pub curve: Vec<geom::Pt>,
    pub start: Option<Rc<Glue>>,
    pub end: Option<Rc<Glue>>,
}

/// Glue is one glued end of a connector.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Glue {
    /// stCxn/endCxn id as written
    pub raw_id: String,
    /// ID is the resolved short id: "" if no object has the id (dangling)
    /// or more than one does (see Candidates).
    pub id: RefCell<String>,
    pub site: i64,
    /// The side of the object's box the site is on (geom::side), "" for
    /// none and for a site that is not derived.
    pub side: Cell<&'static str>,
    /// Candidates lists the short ids of every object with the glue id when
    /// there is more than one. The glue is then ambiguous and resolved to
    /// none of them: PowerPoint's choice is not known.
    pub candidates: RefCell<Rc<[String]>>,
}
