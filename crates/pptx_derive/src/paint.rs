use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Notes collects what a read derived about one object besides its
/// values: the origin of each property and the properties it had to omit,
/// in the order found. The read model copies them onto its object; the
/// property codecs read the values and ignore the notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub omitted: Vec<Omit>,
    pub origin: std::collections::BTreeMap<String, Origin>,
}

/// Omit is one omitted property and the reason.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Omit {
    pub prop: String,
    pub reason: String,
}

impl Notes {
    /// omit records an omitted property with its reason.
    pub(crate) fn omit(&mut self, prop: &str, reason: &str) {
        todo!()
    }

    /// set records the origin of a property.
    pub(crate) fn set(&mut self, prop: &str, o: &str) {
        todo!()
    }

    /// unset removes the origin of a property.
    pub(crate) fn unset(&mut self, prop: &str) {
        todo!()
    }
}

/// ShownColor is a colour as written plus its approximate displayed value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShownColor {
    pub color: Color,
    /// Hex is the displayed RRGGBB ("" if it cannot be resolved), Alpha the
    /// opacity (1 opaque).
    pub hex: String,
    pub alpha: f64,
}

/// Fill is a shape fill as the views show it.
#[derive(Clone, Default)]
pub struct Fill {
    /// Type is none, solid, or the element name of a fill shown as raw XML
    /// (gradFill, blipFill, pattFill).
    pub type_: String,
    pub color: Option<Rc<ShownColor>>,
    /// XML is the raw fill element for gradFill, blipFill and pattFill.
    pub xml: String,
}

/// Line is a shape outline as the views show it. Nil fields were not
/// derived.
#[derive(Clone, Default)]
pub struct Line {
    /// EMU
    pub w: Option<f64>,
    /// a:noFill
    pub none: bool,
    pub color: Option<Rc<ShownColor>>,
    /// FillXML is a non-solid line fill (gradFill, pattFill) as raw XML.
    pub fill_xml: String,
    /// preset dash, or "custom"
    pub dash: String,
    /// rnd, sq, flat
    pub cap: String,
    pub head: Option<Rc<Arrow>>,
    pub tail: Option<Rc<Arrow>>,
}

/// Arrow is a line end.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Arrow {
    /// none, triangle, stealth, diamond, oval, arrow
    pub type_: String,
    /// sm, med, lg ("" if not written)
    pub w: String,
    pub len: String,
}

/// ColorCtx resolves colours on one slide: the theme's colour scheme (nil
/// when no theme is reachable), the colour map in force after the slide's
/// and layout's overrides, and the theme's format scheme for style
/// references.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColorCtx {
    pub scheme: Scheme,
    pub map: ClrMap,
    pub fmt: Option<Node>,
}

/// SlideColorCtx builds the colour context of a slide from its root, its
/// layout's root, its master's root and its theme's root (any may be nil):
/// the master's p:clrMap, replaced by the slide's p:clrMapOvr
/// overrideClrMapping, or when the slide has none (and does not say
/// masterClrMapping), by the layout's.
pub fn slide_color_ctx(slide: Node, layout: impl Into<Option<Node>>, master: impl Into<Option<Node>>, theme: impl Into<Option<Node>>) -> ColorCtx {
    todo!()
}

impl ColorCtx {
    /// ShowColor resolves a colour element for display. phClr is the style
    /// reference colour for schemeClr phClr. Failures are noted against prop.
    pub fn show_color(&self, prop: &str, el: impl Into<Option<Node>>, ph_clr: Option<&Color>, n: &mut Notes) -> Option<Rc<ShownColor>> {
        todo!()
    }
}

/// FillNames are the local names of the fill choice.
pub static FILL_NAMES: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("blipFill", true),
    ("gradFill", true),
    ("grpFill", true),
    ("noFill", true),
    ("pattFill", true),
    ("solidFill", true),
]));

/// FillElem returns the fill choice element among n's children.
pub fn fill_elem(n: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

impl ColorCtx {
    /// FillFrom builds a fill from a fill choice element.
    pub fn fill_from(&self, prop: &str, f: impl Into<Option<Node>>, ph_clr: Option<&Color>, n: &mut Notes) -> Rc<Fill> {
        todo!()
    }

    /// StyleEntry returns the theme format-scheme entry a style reference
    /// points to: list is fillStyleLst, lnStyleLst or effectStyleLst, and idx
    /// 1001+ selects bgFillStyleLst for fills.
    pub fn style_entry(&self, list: &str, idx: i64) -> Option<Node> {
        todo!()
    }
}

/// RefIdx reads a style reference's idx.
pub fn ref_idx(ref_: impl Into<Option<Node>>) -> Option<i64> {
    todo!()
}

/// ObjectStyle returns the p:style that applies to an object: its own, else
/// the first in its placeholder chain.
pub fn object_style(chain: &[Link]) -> Option<Node> {
    todo!()
}

/// SpPrChain maps an object chain to the chain of its shape properties
/// (p:spPr; nil where a link has none).
pub fn sp_pr_chain(chain: &[Link]) -> Vec<Link> {
    todo!()
}

impl ColorCtx {
    /// ReadFill resolves a fill through the shape-property chain (the
    /// object's own spPr, then its placeholders'), then the style's fillRef.
    /// gfill is the enclosing group's fill for a:grpFill (nil if not derived);
    /// group is set for a group's own fill, which has no style. Origins and
    /// omissions are noted against "fill".
    pub fn read_fill(&self, chain: &[Link], style: impl Into<Option<Node>>, gfill: Option<&Fill>, group: bool, n: Option<&mut Notes>) -> Option<Rc<Fill>> {
        todo!()
    }
}

/// lineSrc is one source of outline properties.
#[derive(Clone, Default)]
pub(crate) struct LineSrc {
    pub(crate) ln: Option<Node>,
    pub(crate) origin: Origin,
    pub(crate) ph: Option<Rc<Color>>,
    /// lnRef idx 0
    pub(crate) none: bool,
}

impl ColorCtx {
    /// ReadLine resolves each outline property separately through the
    /// shape-property chain's a:ln elements, then the style's lnRef. Origins
    /// and omissions are noted against "line" and "line.*".
    pub fn read_line(&self, chain: &[Link], style: impl Into<Option<Node>>, n: &mut Notes) -> Option<Rc<Line>> {
        todo!()
    }
}

/// Geom is a preset geometry with its adjust values as stored, or a custom
/// geometry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Geom {
    /// "" for custGeom
    pub preset: String,
    pub adj: Vec<Adjust>,
    /// Custom is set for custGeom; Elem is then the a:custGeom element.
    pub custom: bool,
    pub elem: Option<Node>,
}

/// ReadGeom finds an object's geometry through its chain (the object, then
/// its placeholders): the first a:prstGeom or a:custGeom in a p:spPr.
pub fn read_geom(chain: &[Link]) -> Option<(Geom, Origin)> {
    todo!()
}

/// ReadAdj reads a guide list (avLst, gdLst) as written.
pub fn read_adj(av: impl Into<Option<Node>>) -> Vec<Adjust> {
    todo!()
}
