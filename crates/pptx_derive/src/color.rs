use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NS is the DrawingML main namespace.
pub const NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// Mod is one colour modifier as written: its element name and integer
/// value ("" for modifiers without one, such as inv or gray).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Mod {
    pub name: String,
    pub val: String,
}

/// Color is a DrawingML colour as written: one of srgbClr, schemeClr,
/// sysClr, prstClr, hslClr or scrgbClr, with its modifiers in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Color {
    /// srgb, scheme, sys, prst, hsl, scrgb
    pub kind: String,
    /// Val is the hex value (srgb), scheme name (scheme), system colour
    /// name (sys) or preset name (prst).
    pub val: String,
    /// LastClr is a system colour's last computed value, if written.
    pub last_clr: String,
    /// Comp holds hsl (hue, sat, lum) or scrgb (r, g, b) components.
    pub comp: [i64; 3],
    pub mods: Vec<Mod>,
    /// Invalid says why a component could not be read ("" if all were);
    /// such a colour does not resolve.
    pub invalid: String,
}

pub(crate) static COLOR_KINDS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("hslClr", "hsl"),
    ("prstClr", "prst"),
    ("schemeClr", "scheme"),
    ("scrgbClr", "scrgb"),
    ("srgbClr", "srgb"),
    ("sysClr", "sys"),
]));

/// ColorElement returns the local name of the element of a colour kind
/// (srgb is srgbClr), "" for an unknown kind.
pub fn color_element(kind: &str) -> String {
    todo!()
}

/// ColorComponents returns the component attributes of an hsl or scrgb
/// colour, in Comp order; ok is false for other kinds.
pub fn color_components(kind: &str) -> ([String; 3], bool) {
    todo!()
}

/// ColorElem returns the first colour element child of n (as in a:solidFill
/// or a fillRef), or nil.
pub fn color_elem(n: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

/// ParseColor reads a colour element. It returns false for elements that
/// are not colours.
pub fn parse_color(n: impl Into<Option<Node>>) -> Option<Color> {
    todo!()
}

/// attrPct reads a required integer or percentage component attribute.
pub(crate) fn attr_pct(n: Node, name: &str) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// parsePct parses an integer value, accepting the "50%" form of the
/// transitional schema as 50000.
pub(crate) fn parse_pct(s: &str) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// Scheme is a theme's colour scheme (a:clrScheme), by slot name (dk1, lt1,
/// dk2, lt2, accent1-6, hlink, folHlink).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scheme(pub std::collections::BTreeMap<String, Color>);

/// ClrMap is a colour map (p:clrMap or an override): logical names such as
/// bg1 and tx1 mapped to scheme slots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClrMap(pub std::collections::BTreeMap<String, String>);

/// ParseClrMap reads the attributes of a p:clrMap or a:overrideClrMapping.
pub fn parse_clr_map(n: impl Into<Option<Node>>) -> ClrMap {
    todo!()
}

/// ParseScheme reads an a:clrScheme.
pub fn parse_scheme(n: impl Into<Option<Node>>) -> Scheme {
    todo!()
}

gostd::sentinel! {
    /// Errors from colour resolution.
    pub fn err_unresolved_scheme = "scheme colour not in the colour map or theme"
}

gostd::sentinel! {
    pub fn err_sys_no_last_clr = "system colour without lastClr"
}

gostd::sentinel! {
    pub fn err_unknown_preset = "unknown preset colour"
}

gostd::sentinel! {
    pub fn err_ph_clr = "phClr outside a style reference"
}

impl ClrMap {
    /// Slot maps a scheme colour name through the colour map to a theme slot:
    /// bg1 -> lt1 and so on. Names the map does not mention are slots already.
    pub fn slot(&self, name: &str) -> String {
        todo!()
    }
}

/// Resolved is a colour resolved for display.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    /// RRGGBB, approximate when modifiers apply
    pub hex: String,
    /// 1 is opaque
    pub alpha: f64,
}

impl Scheme {
    /// Resolve computes the displayed colour of c. phClr, if not nil, is the
    /// colour that replaces schemeClr phClr (the colour of the style reference
    /// being resolved). Modifiers are applied in order with the method of
    /// LibreOffice's oox import (color.cxx): luminance and saturation in HSL,
    /// tint and shade in linear RGB with gamma 2.3. PowerPoint's own arithmetic
    /// is not documented, so the hex is approximate.
    pub fn resolve(&self, c: &Color, m: &ClrMap, ph_clr: Option<&Color>) -> std::result::Result<Resolved, gostd::Error> {
        todo!()
    }

    /// base returns c's base colour as RGB components and the modifiers to
    /// apply, following scheme and placeholder references.
    pub(crate) fn base(&self, c: &Color, m: &ClrMap, ph_clr: Option<&Color>, depth: i64) -> std::result::Result<([i64; 3], Vec<Mod>), gostd::Error> {
        todo!()
    }
}

/// parseHex parses a 6-digit hex colour into RGB components.
pub(crate) fn parse_hex(h: &str) -> std::result::Result<[i64; 3], gostd::Error> {
    todo!()
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub(crate) enum ColorMode {
    #[default]
    ModeRGB = 0,
    ModeCRGB = 1,
    ModeHSL = 2,
}

pub(crate) const MAX_PERCENT: i64 = 100000;

pub(crate) const MAX_DEGREE: i64 = 21600000;

pub(crate) const DEC_GAMMA: f64 = 2.3;

pub(crate) const INC_GAMMA: f64 = 0.43478260869565216;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ColorState {
    pub(crate) mode: ColorMode,
    pub(crate) c: [i64; 3],
    pub(crate) alpha: i64,
}

/// gamma applies exponent g to a percent value.
pub(crate) fn gamma(v: i64, g: f64) -> i64 {
    todo!()
}

/// clamp limits v to the range lo..hi.
pub(crate) fn clamp(v: i64, lo: i64, hi: i64) -> i64 {
    todo!()
}

impl ColorState {
    /// toRGB converts the colour state to sRGB 0..255.
    pub(crate) fn to_rgb(&mut self) {
        todo!()
    }

    /// toCRGB converts the colour state to linear CRGB.
    pub(crate) fn to_crgb(&mut self) {
        todo!()
    }

    /// toHSL converts the colour state to HSL components.
    pub(crate) fn to_hsl(&mut self) {
        todo!()
    }

    /// apply applies one colour modifier to the state.
    pub(crate) fn apply(&mut self, m: &Mod) {
        todo!()
    }
}
