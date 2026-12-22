use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RGB is a colour's red, green and blue components, 0 to 255.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RGB(pub [u8; 3]);

impl RGB {
    /// Hex returns c as Visio stores a colour value, "#RRGGBB" in upper
    /// case.
    pub fn hex(self) -> String {
        todo!()
    }
}

/// ParseHex returns the colour of a "#RRGGBB" value (vsd.Color's
/// spelling), and false when v is not one.
pub fn parse_hex(v: &str) -> Option<RGB> {
    todo!()
}

impl RGB {
    /// Lum returns c's luminance in the HSL colour space, 0 to 1: the mean
    /// of its largest and smallest component (the QuickStyleVariation rule,
    /// MS-VSDX 2.4.4.278).
    pub fn lum(self) -> f64 {
        todo!()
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
    pub(crate) fn color(&self, el: impl Into<Option<Node>>, ph: Option<&RGB>) -> std::result::Result<RGB, gostd::Error> {
        todo!()
    }
}

/// applyMods applies the modifier children of colour element el to c:
/// shade only (ISO/IEC 29500-1 20.1.2.3.31), each in document order;
/// any other child is an error naming it.
pub(crate) fn apply_mods(c: RGB, el: Node) -> std::result::Result<RGB, gostd::Error> {
    todo!()
}

/// shade returns c with each component's linear-light value multiplied
/// by f (0 to 1), converted back to sRGB and rounded to the nearest
/// integer.
pub(crate) fn shade(c: RGB, f: f64) -> RGB {
    todo!()
}

/// toLinear is the sRGB decoding function of IEC 61966-2-1: an sRGB
/// component in 0..1 to linear light.
pub(crate) fn to_linear(v: f64) -> f64 {
    todo!()
}

/// fromLinear is the sRGB encoding function of IEC 61966-2-1: linear
/// light in 0..1 to an sRGB component.
pub(crate) fn from_linear(v: f64) -> f64 {
    todo!()
}
