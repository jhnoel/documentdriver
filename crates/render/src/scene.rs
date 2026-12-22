use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Scene is a page as plain drawing items, in points with y down: what
/// a format's drawing view draws, written as SVG by SVG and rasterised
/// by Rasterise, so the two always draw the same marks. Every item is
/// drawn with the most basic means a rasteriser has: filled paths and
/// solid strokes of straight and cubic segments, text runs and images;
/// dashes, arrowheads, hatches and text decorations are already
/// expanded into such items, because common SVG rasterisers (MuPDF,
/// behind PyMuPDF, among them) ignore stroke-dasharray, markers,
/// clipping and pattern paint.
#[derive(Clone, Default)]
pub struct Scene {
    pub w: f64,
    pub h: f64,
    /// Background is the page colour "#RRGGBB" ("" for none).
    pub background: String,
    /// Attrs are data attributes of the root element (name, value),
    /// in order.
    pub attrs: RefCell<Vec<[String; 2]>>,
    pub groups: RefCell<Vec<Group>>,
}

/// Group is one object's items, painted in order.
#[derive(Clone, Default)]
pub struct Group {
    pub id: String,
    pub attrs: Vec<[String; 2]>,
    pub items: RefCell<Vec<Item>>,
}

/// ItemKind is what an item draws.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemKind(pub u8);

/// Item kinds: a filled path, a stroked path, a line of text and an
/// image.
pub const FILL_ITEM: ItemKind = ItemKind(1);

pub const STROKE_ITEM: ItemKind = ItemKind(2);

pub const TEXT_ITEM: ItemKind = ItemKind(3);

pub const IMAGE_ITEM: ItemKind = ItemKind(4);

/// Item is one drawing mark.
#[derive(Clone, Default)]
pub struct Item {
    pub kind: ItemKind,
    /// Path is the outline to fill (non-zero winding) or the lines to
    /// stroke; a stroke has butt caps and round joins.
    pub path: Path,
    /// Color is "#RRGGBB"; Opacity in (0, 1] (0 is read as 1).
    pub color: String,
    pub opacity: f64,
    /// Width is a stroke's width in points.
    pub width: f64,
    /// Attrs are data attributes of the item's element.
    pub attrs: Vec<[String; 2]>,
    pub text: Option<Rc<TextLine>>,
    pub image: Option<Rc<Image>>,
}

/// Path is a sequence of segments; each subpath starts with a move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path(pub Vec<Seg>);

/// Seg is one segment: Op 'M' (move to P[0]), 'L' (line to P[0]), 'C'
/// (cubic Bézier through P[0], P[1] to P[2]) or 'Z' (close the
/// subpath).
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Seg {
    pub op: u8,
    pub p: [geom::Pt; 3],
}

/// TextLine is one line of text: Frame maps its space (points, y down)
/// to the page; X and Y are the anchor and the baseline in that space,
/// Anchor "start", "middle" or "end"; Spans are its runs in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLine {
    pub frame: geom::Affine,
    pub x: f64,
    pub y: f64,
    pub anchor: String,
    pub spans: Vec<Span>,
}

/// Span is a run of text in one style: Family is the CSS font family
/// list, Size in points, Color "#RRGGBB".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub family: String,
    pub size: f64,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
}

/// Image is a picture: Frame maps the unit square (0..1, y down) to
/// the page; Data the encoded image of media type Type; Crop the part
/// of the image shown, as fractions [x, y, w, h] of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Image {
    pub frame: geom::Affine,
    pub type_: String,
    pub data: Vec<u8>,
    pub crop: [f64; 4],
}

impl Path {
    /// MoveTo appends a move.
    pub fn move_to(&self, pt: geom::Pt) -> Path {
        todo!()
    }

    /// LineTo appends a line.
    pub fn line_to(&self, pt: geom::Pt) -> Path {
        todo!()
    }

    /// CubicTo appends a cubic Bézier.
    pub fn cubic_to(&self, c1: geom::Pt, c2: geom::Pt, pt: geom::Pt) -> Path {
        todo!()
    }

    /// Close appends a close.
    pub fn close(&self) -> Path {
        todo!()
    }
}

/// Polygon returns the closed path through pts.
pub fn polygon(pts: &[geom::Pt]) -> Path {
    todo!()
}
