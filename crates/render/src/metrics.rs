use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// metricClass is which embedded family draws a face.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum MetricClass {
    #[default]
    ClassCalibri = 0,
    ClassSans = 1,
    ClassSerif = 2,
}

/// faceClass returns the embedded family that draws a face name: Calibri and
/// Carlito (and an unnamed face, Visio's default theme font being
/// Calibri) measure as Carlito; Times, Times New Roman, Georgia,
/// Cambria, Liberation Serif and Garamond-like serif faces as
/// Liberation Serif; every other face as Liberation Sans.
/// A CSS family list (Family's result) is classed by its first name.
pub(crate) fn face_class(face: &str) -> MetricClass {
    todo!()
}

/// Family returns the CSS font-family list for a face: the face itself,
/// then the metric-compatible open face the renderer measures with,
/// then the generic family, so a viewer without the face draws text of
/// the width the layout assumed.
pub fn family(face: &str) -> String {
    todo!()
}

/// RuneWidth returns the advance of r in ems in a face, weight and
/// slant: the advance of the glyph the renderer draws for it
/// (glyphFor: the face's font, else the fallback by coverage), a tab
/// four spaces, and 0 for a character no embedded font has.
pub fn rune_width(face: &str, bold: bool, italic: bool, r: char) -> f64 {
    todo!()
}

/// TextWidth returns the width of s in points at size points.
pub fn text_width(face: &str, bold: bool, italic: bool, size: f64, s: &str) -> f64 {
    todo!()
}
