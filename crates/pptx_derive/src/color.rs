use crate::*;
use gostd::fmt::q;
use gostd::math;
use gostd::strconv;
use ooxml_tree::Node;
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

pub(crate) static COLOR_KINDS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("hslClr", "hsl"),
            ("prstClr", "prst"),
            ("schemeClr", "scheme"),
            ("scrgbClr", "scrgb"),
            ("srgbClr", "srgb"),
            ("sysClr", "sys"),
        ])
    });

/// ColorElement returns the local name of the element of a colour kind
/// (srgb is srgbClr), "" for an unknown kind.
pub fn color_element(kind: &str) -> String {
    COLOR_KINDS
        .iter()
        .find(|(_, k)| **k == kind)
        .map(|(el, _)| el.to_string())
        .unwrap_or_default()
}

/// ColorComponents returns the component attributes of an hsl or scrgb
/// colour, in Comp order; ok is false for other kinds.
pub fn color_components(kind: &str) -> ([String; 3], bool) {
    match kind {
        "hsl" => (["hue", "sat", "lum"].map(String::from), true),
        "scrgb" => (["r", "g", "b"].map(String::from), true),
        _ => (Default::default(), false),
    }
}

/// ColorElem returns the first colour element child of n (as in a:solidFill
/// or a fillRef), or nil.
pub fn color_elem(n: impl Into<Option<Node>>) -> Option<Node> {
    n.into()?
        .elements_seq()
        .find(|&c| COLOR_KINDS.contains_key(c.local()) && in_(c, DML))
}

/// ParseColor reads a colour element. It returns false for elements that
/// are not colours.
pub fn parse_color(n: impl Into<Option<Node>>) -> Option<Color> {
    let n = n.into()?;
    if !in_(n, DML) {
        return None;
    }
    let kind = *COLOR_KINDS.get(n.local())?;
    let mut c = Color {
        kind: kind.to_string(),
        ..Default::default()
    };
    match kind {
        "srgb" | "scheme" | "sys" | "prst" => {
            c.val = attr_or_empty(n, "val");
            if kind == "srgb" {
                c.val = gostd::strings::to_upper(&c.val);
            }
            if kind == "sys" {
                c.last_clr = attr_or_empty(n, "lastClr");
            }
        }
        _ => {
            for (i, a) in color_components(kind).0.iter().enumerate() {
                match attr_pct(n, a) {
                    Ok(v) => c.comp[i] = v,
                    Err(err) => {
                        c.invalid = err.to_string();
                        break;
                    }
                }
            }
        }
    }
    c.mods = n
        .elements_seq()
        .map(|m| Mod {
            name: m.local().to_string(),
            val: attr_or_empty(m, "val"),
        })
        .collect();
    Some(c)
}

/// attrPct reads a required integer or percentage component attribute.
pub(crate) fn attr_pct(n: Node, name: &str) -> std::result::Result<i64, gostd::Error> {
    let Some(s) = n.attr(name) else {
        return Err(AttrError::new(n.name(), name, "", err_absent()));
    };
    parse_pct(&s).map_err(|_| {
        AttrError::new(
            n.name(),
            name,
            &s,
            gostd::errors::new("not an integer or percentage"),
        )
    })
}

/// parsePct parses an integer value, accepting the "50%" form of the
/// transitional schema as 50000.
pub(crate) fn parse_pct(s: &str) -> std::result::Result<i64, gostd::Error> {
    if let Some(p) = s.strip_suffix('%') {
        return Ok(math::to_int(
            (strconv::parse_float(p, 64)? * 1000.0).round(),
        ));
    }
    strconv::parse_int(s, 10, 64)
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
    let mut m = ClrMap::default();
    let Some(n) = n.into() else { return m };
    for a in n.attrs() {
        if !a.name.contains(':') && a.name != "xmlns" {
            m.0.insert(a.name.to_string(), a.value.into_owned());
        }
    }
    m
}

/// ParseScheme reads an a:clrScheme.
pub fn parse_scheme(n: impl Into<Option<Node>>) -> Scheme {
    let mut s = Scheme::default();
    let Some(n) = n.into() else { return s };
    for slot in n.elements_seq() {
        if let Some(c) = parse_color(color_elem(slot)) {
            s.0.insert(slot.local().to_string(), c);
        }
    }
    s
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
        self.0
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_string())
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
    pub fn resolve(
        &self,
        c: &Color,
        m: &ClrMap,
        ph_clr: Option<&Color>,
    ) -> std::result::Result<Resolved, gostd::Error> {
        let (base, mods) = self.base(c, m, ph_clr, 0)?;
        let mut st = ColorState {
            mode: ColorMode::ModeRGB,
            c: base,
            alpha: 100000,
        };
        for md in &mods {
            st.apply(md);
        }
        st.to_rgb();
        Ok(Resolved {
            hex: format!("{:02X}{:02X}{:02X}", st.c[0], st.c[1], st.c[2]),
            alpha: st.alpha as f64 / 100000.0,
        })
    }

    /// base returns c's base colour as RGB components and the modifiers to
    /// apply, following scheme and placeholder references.
    pub(crate) fn base(
        &self,
        c: &Color,
        m: &ClrMap,
        ph_clr: Option<&Color>,
        depth: i64,
    ) -> std::result::Result<([i64; 3], Vec<Mod>), gostd::Error> {
        if depth > 4 {
            return Err(err_unresolved_scheme());
        }
        if !c.invalid.is_empty() {
            return Err(gostd::errors::new(c.invalid.as_str()));
        }
        let shown = |mode| {
            let mut st = ColorState {
                mode,
                c: c.comp,
                alpha: 0,
            };
            st.to_rgb();
            st.c
        };
        let with_mods = |(v, mut mods): ([i64; 3], Vec<Mod>)| {
            mods.extend(c.mods.iter().cloned());
            (v, mods)
        };
        match c.kind.as_str() {
            "srgb" => Ok((parse_hex(&c.val)?, c.mods.clone())),
            "sys" => {
                if c.last_clr.is_empty() {
                    return Err(err_sys_no_last_clr());
                }
                Ok((parse_hex(&c.last_clr)?, c.mods.clone()))
            }
            "prst" => match PRESET_COLORS.get(c.val.as_str()) {
                Some(h) => Ok((parse_hex(h)?, c.mods.clone())),
                None => {
                    let e = err_unknown_preset();
                    Err(gostd::errorf!(wrap e; "{e} {}", q(&c.val)))
                }
            },
            "hsl" => Ok((shown(ColorMode::ModeHSL), c.mods.clone())),
            "scrgb" => Ok((shown(ColorMode::ModeCRGB), c.mods.clone())),
            "scheme" if c.val == "phClr" => match ph_clr {
                None => Err(err_ph_clr()),
                Some(ph) => self.base(ph, m, None, depth + 1).map(with_mods),
            },
            "scheme" => match self.0.get(&m.slot(&c.val)) {
                Some(t) if t.kind != "scheme" => self.base(t, m, None, depth + 1).map(with_mods),
                _ => {
                    let e = err_unresolved_scheme();
                    Err(gostd::errorf!(wrap e; "{e}: {}", c.val))
                }
            },
            kind => Err(gostd::errorf!("unknown colour kind {}", q(kind))),
        }
    }
}

/// parseHex parses a 6-digit hex colour into RGB components.
pub(crate) fn parse_hex(h: &str) -> std::result::Result<[i64; 3], gostd::Error> {
    let bad = || gostd::errorf!("bad hex colour {}", q(h));
    if h.len() != 6 {
        return Err(bad());
    }
    let v = strconv::parse_uint(h, 16, 32).map_err(|_| bad())? as i64;
    Ok([v >> 16 & 0xff, v >> 8 & 0xff, v & 0xff])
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

/// MAX_PERCENT for float arithmetic.
const PERCENT: f64 = 100000.0;

pub(crate) const MAX_DEGREE: i64 = 21600000;

pub(crate) const DEC_GAMMA: f64 = 2.3;

pub(crate) const INC_GAMMA: f64 = 0.43478260869565216;

#[derive(Debug)]
pub(crate) struct ColorState {
    pub(crate) mode: ColorMode,
    pub(crate) c: [i64; 3],
    pub(crate) alpha: i64,
}

/// gamma applies exponent g to a percent value.
pub(crate) fn gamma(v: i64, g: f64) -> i64 {
    math::to_int(math::pow(v as f64 / PERCENT, g) * PERCENT + 0.5)
}

/// scaled returns c times v, a percentage, truncated.
fn scaled(c: i64, v: i64) -> i64 {
    math::to_int(c as f64 * v as f64 / PERCENT)
}

/// clamp limits v to the range lo..hi.
pub(crate) fn clamp(v: i64, lo: i64, hi: i64) -> i64 {
    lo.max(v.min(hi))
}

impl ColorState {
    /// toRGB converts the colour state to sRGB 0..255.
    pub(crate) fn to_rgb(&mut self) {
        match self.mode {
            ColorMode::ModeRGB => {}
            ColorMode::ModeCRGB => {
                for c in &mut self.c {
                    *c = gamma(clamp(*c, 0, MAX_PERCENT), INC_GAMMA) * 255 / MAX_PERCENT;
                }
            }
            ColorMode::ModeHSL => {
                let [h, sat, lum] = self.c;
                let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
                if sat == 0 || lum == MAX_PERCENT {
                    r = lum as f64 / PERCENT;
                    (g, b) = (r, r);
                } else if lum > 0 {
                    let hue = h as f64 / MAX_DEGREE as f64 * 6.0;
                    if hue <= 1.0 {
                        (r, g) = (1.0, hue);
                    } else if hue <= 2.0 {
                        (r, g) = (2.0 - hue, 1.0);
                    } else if hue <= 3.0 {
                        (g, b) = (1.0, hue - 2.0);
                    } else if hue <= 4.0 {
                        (g, b) = (4.0 - hue, 1.0);
                    } else if hue <= 5.0 {
                        (r, b) = (hue - 4.0, 1.0);
                    } else {
                        (r, b) = (1.0, 6.0 - hue);
                    }
                    let fs = sat as f64 / PERCENT;
                    (r, g, b) = (
                        (r - 0.5) * fs + 0.5,
                        (g - 0.5) * fs + 0.5,
                        (b - 0.5) * fs + 0.5,
                    );
                    let fl = 2.0 * lum as f64 / PERCENT - 1.0;
                    if fl < 0.0 {
                        let k = fl + 1.0;
                        (r, g, b) = (r * k, g * k, b * k);
                    } else if fl > 0.0 {
                        let k = 1.0 - fl;
                        (r, g, b) = (
                            1.0 - (1.0 - r) * k,
                            1.0 - (1.0 - g) * k,
                            1.0 - (1.0 - b) * k,
                        );
                    }
                }
                self.c = [r, g, b].map(|v| math::to_int(v * 255.0 + 0.5));
            }
        }
        self.mode = ColorMode::ModeRGB;
        self.c = self.c.map(|c| clamp(c, 0, 255));
    }

    /// toCRGB converts the colour state to linear CRGB.
    pub(crate) fn to_crgb(&mut self) {
        if self.mode == ColorMode::ModeHSL {
            self.to_rgb();
        }
        if self.mode == ColorMode::ModeRGB {
            self.c = self.c.map(|c| gamma(c * MAX_PERCENT / 255, DEC_GAMMA));
        }
        self.mode = ColorMode::ModeCRGB;
    }

    /// toHSL converts the colour state to HSL components.
    pub(crate) fn to_hsl(&mut self) {
        if self.mode == ColorMode::ModeCRGB {
            self.to_rgb();
        }
        if self.mode != ColorMode::ModeRGB {
            return;
        }
        // Every value below is finite and in the range of i64.
        let [r, g, b] = self.c.map(|c| c as f64 / 255.0);
        let (mn, mx) = (r.min(g.min(b)), r.max(g.max(b)));
        let d = mx - mn;
        let h = if d == 0.0 {
            0
        } else if mx == r {
            (((g - b) / d * 60.0 + 360.0) * 60000.0 + 0.5) as i64 % MAX_DEGREE
        } else if mx == g {
            (((b - r) / d * 60.0 + 120.0) * 60000.0 + 0.5) as i64
        } else {
            (((r - g) / d * 60.0 + 240.0) * 60000.0 + 0.5) as i64
        };
        let l = ((mn + mx) / 2.0 * PERCENT + 0.5) as i64;
        let sat = if l == 0 || l == MAX_PERCENT {
            0
        } else if l <= 50000 {
            (d / (mn + mx) * PERCENT + 0.5) as i64
        } else {
            (d / (2.0 - mx - mn) * PERCENT + 0.5) as i64
        };
        self.c = [h, sat, l];
        self.mode = ColorMode::ModeHSL;
    }

    /// set replaces component i with v when it lies in 0..=mx.
    fn set(&mut self, i: usize, v: Option<i64>, mx: i64) {
        if let Some(v) = v.filter(|v| (0..=mx).contains(v)) {
            self.c[i] = v;
        }
    }

    /// modulate multiplies component i by v, a percentage.
    fn modulate(&mut self, i: usize, v: Option<i64>, mx: i64) {
        if let Some(v) = v {
            self.c[i] = clamp(scaled(self.c[i], v), 0, mx);
        }
    }

    /// offset adds v to component i.
    fn offset(&mut self, i: usize, v: Option<i64>, mx: i64) {
        if let Some(v) = v {
            self.c[i] = clamp(self.c[i].wrapping_add(v), 0, mx);
        }
    }

    /// gray_at_ends drops the saturation of black and white.
    fn gray_at_ends(&mut self) {
        if self.c[2] == 0 || self.c[2] == MAX_PERCENT {
            self.c[1] = 0;
        }
    }

    /// apply applies one colour modifier to the state.
    pub(crate) fn apply(&mut self, m: &Mod) {
        let v = parse_pct(&m.val).ok();
        let percent = v.filter(|v| (0..=MAX_PERCENT).contains(v));
        match m.name.as_str() {
            "red" | "green" | "blue" | "redMod" | "greenMod" | "blueMod" | "redOff"
            | "greenOff" | "blueOff" => {
                self.to_crgb();
                let i = match m.name.as_bytes()[0] {
                    b'r' => 0,
                    b'g' => 1,
                    _ => 2,
                };
                if m.name.ends_with("Mod") {
                    self.modulate(i, v, MAX_PERCENT);
                } else if m.name.ends_with("Off") {
                    self.offset(i, v, MAX_PERCENT);
                } else {
                    self.set(i, v, MAX_PERCENT);
                }
            }
            "hue" => {
                self.to_hsl();
                self.set(0, v, MAX_DEGREE);
            }
            "hueMod" => {
                self.to_hsl();
                self.modulate(0, v, MAX_DEGREE);
            }
            "hueOff" => {
                self.to_hsl();
                self.offset(0, v, MAX_DEGREE);
            }
            "sat" => {
                self.to_hsl();
                self.set(1, v, MAX_PERCENT);
            }
            "satMod" => {
                self.to_hsl();
                self.modulate(1, v, MAX_PERCENT);
            }
            "satOff" => {
                self.to_hsl();
                self.offset(1, v, MAX_PERCENT);
            }
            "lum" => {
                self.to_hsl();
                self.set(2, v, MAX_PERCENT);
                self.gray_at_ends();
            }
            "lumMod" => {
                self.to_hsl();
                self.modulate(2, v, MAX_PERCENT);
                self.gray_at_ends();
            }
            "lumOff" => {
                self.to_hsl();
                self.offset(2, v, MAX_PERCENT);
                self.gray_at_ends();
            }
            "shade" => {
                self.to_crgb();
                if let Some(v) = percent {
                    let f = v as f64 / PERCENT;
                    self.c = self.c.map(|c| (c as f64 * f) as i64);
                }
            }
            "tint" => {
                self.to_crgb();
                if let Some(v) = percent {
                    let f = v as f64 / PERCENT;
                    self.c = self
                        .c
                        .map(|c| (PERCENT - (MAX_PERCENT - c) as f64 * f) as i64);
                }
            }
            "gray" => {
                self.to_rgb();
                let g = (self.c[0] * 22 + self.c[1] * 72 + self.c[2] * 6) / 100;
                self.c = [g, g, g];
            }
            "comp" => {
                self.to_hsl();
                self.c[0] = (self.c[0] + 180 * 60000) % MAX_DEGREE;
            }
            "inv" => {
                self.to_crgb();
                self.c = self.c.map(|c| MAX_PERCENT - c);
            }
            "gamma" => {
                self.to_crgb();
                self.c = self.c.map(|c| gamma(c, INC_GAMMA));
            }
            "invGamma" => {
                self.to_crgb();
                self.c = self.c.map(|c| gamma(c, DEC_GAMMA));
            }
            "alpha" => {
                if let Some(v) = v {
                    self.alpha = clamp(v, 0, MAX_PERCENT);
                }
            }
            "alphaMod" => {
                if let Some(v) = v {
                    self.alpha = clamp(scaled(self.alpha, v), 0, MAX_PERCENT);
                }
            }
            "alphaOff" => {
                if let Some(v) = v {
                    self.alpha = clamp(self.alpha.wrapping_add(v), 0, MAX_PERCENT);
                }
            }
            _ => {}
        }
    }
}
