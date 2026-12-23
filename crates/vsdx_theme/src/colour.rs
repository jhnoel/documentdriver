use crate::*;
use gostd::fmt::q;
use gostd::{bail, math};
use ooxml_tree::Node;
use vsdx_vsd::NS_DRAWING_ML;

/// RGB is a colour's red, green and blue components, 0 to 255.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RGB(pub [u8; 3]);

impl RGB {
    /// Hex returns c as Visio stores a colour value, "#RRGGBB" in upper
    /// case.
    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

/// ParseHex returns the colour of a "#RRGGBB" value (vsd.Color's
/// spelling), and false when v is not one.
pub fn parse_hex(v: &str) -> Option<RGB> {
    let h = vsdx_vsd::color(v)?;
    let mut c = RGB::default();
    for (i, x) in c.0.iter_mut().enumerate() {
        *x = gostd::strconv::parse_uint(h.get(1 + 2 * i..3 + 2 * i)?, 16, 8).ok()? as u8;
    }
    Some(c)
}

impl RGB {
    /// Lum returns c's luminance in the HSL colour space, 0 to 1: the mean
    /// of its largest and smallest component (the QuickStyleVariation rule,
    /// MS-VSDX 2.4.4.278).
    pub fn lum(self) -> f64 {
        let [r, g, b] = self.0;
        let hi = r.max(g).max(b);
        let lo = r.min(g).min(b);
        (f64::from(hi) + f64::from(lo)) / 2.0 / 255.0
    }
}

impl Theme {
    /// color evaluates DrawingML colour element el (ISO/IEC 29500-1
    /// 20.1.2.3): srgbClr, a sysClr with lastClr, or a schemeClr naming a
    /// colour scheme slot (dk1 to folHlink) or phClr, which is ph; nil ph
    /// makes phClr an error. Its only modifier evaluated is shade, applied
    /// to the linear-light components (sRGB transfer function, IEC
    /// 61966-2-1) and rounded, as the corpus's cached values show
    /// (docs/vsdx-design.md, Theme resolution). Any other modifier, and a
    /// scheme colour that names another scheme colour, is an error.
    pub(crate) fn color(&self, el: Option<Node>, ph: Option<RGB>) -> gostd::Result<RGB> {
        let Some(el) = el else { bail!("no colour") };
        if el.space() != NS_DRAWING_ML {
            bail!("colour {} not derived", el.local());
        }
        let base = match el.local() {
            "srgbClr" => {
                let v = el.attr("val").unwrap_or_default();
                match parse_hex(&format!("#{v}")) {
                    Some(c) => c,
                    None => bail!("colour {} not derived", q(&v)),
                }
            }
            "sysClr" => match el.attr("lastClr").and_then(|v| parse_hex(&format!("#{v}"))) {
                Some(c) => c,
                None => bail!("system colour without lastClr not derived"),
            },
            "schemeClr" => {
                let v = el.attr("val").unwrap_or_default();
                if v == "phClr" {
                    match ph {
                        Some(c) => c,
                        None => bail!("phClr outside a style not derived"),
                    }
                } else {
                    let Some(&slot) = self.colors.get(&*v) else {
                        bail!("scheme colour {v} not derived")
                    };
                    if slot.local() == "schemeClr" {
                        bail!("scheme colour {v} names a scheme colour");
                    }
                    self.color(Some(slot), None)?
                }
            }
            local => bail!("colour {local} not derived"),
        };
        apply_mods(base, el)
    }
}

/// applyMods applies the modifier children of colour element el to c:
/// shade only (ISO/IEC 29500-1 20.1.2.3.31), each in document order;
/// any other child is an error naming it.
pub(crate) fn apply_mods(mut c: RGB, el: Node) -> gostd::Result<RGB> {
    for m in el.elements_seq() {
        if !m.is(NS_DRAWING_ML, "shade") {
            bail!("colour modifier {} not derived", m.local());
        }
        match int_attr(m, "val") {
            Some(v) if v <= 100_000 => c = shade(c, v as f64 / 100_000.0),
            _ => bail!("shade value not derived"),
        }
    }
    Ok(c)
}

/// shade returns c with each component's linear-light value multiplied
/// by f (0 to 1), converted back to sRGB and rounded to the nearest
/// integer.
pub(crate) fn shade(c: RGB, f: f64) -> RGB {
    RGB(c.0.map(|v| {
        let lin = to_linear(f64::from(v) / 255.0) * f;
        math::min(255.0, math::max(0.0, from_linear(lin) * 255.0)).round() as u8
    }))
}

/// toLinear is the sRGB decoding function of IEC 61966-2-1: an sRGB
/// component in 0..1 to linear light.
pub(crate) fn to_linear(v: f64) -> f64 {
    if v <= 0.04045 {
        return v / 12.92;
    }
    math::pow((v + 0.055) / 1.055, 2.4)
}

/// fromLinear is the sRGB encoding function of IEC 61966-2-1: linear
/// light in 0..1 to an sRGB component.
pub(crate) fn from_linear(v: f64) -> f64 {
    if v <= 0.0031308 {
        return 12.92 * v;
    }
    // Go rounds the constant 1/2.4 once; 1.0 / 2.4 would round twice.
    1.055 * math::pow(v, 5.0 / 12.0) - 0.055
}
