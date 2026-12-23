use crate::*;
use gostd::strings;

/// metricClass is which embedded family draws a face: Calibri-like (Carlito), Arial-like (Liberation Sans)
/// and Times-like (Liberation Serif).
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum MetricClass {
    Calibri = 0,
    Sans = 1,
    Serif = 2,
}

/// faceClass returns the embedded family that draws a face name: Calibri and
/// Carlito (and an unnamed face, Visio's default theme font being
/// Calibri) measure as Carlito; Times, Times New Roman, Georgia,
/// Cambria, Liberation Serif and Garamond-like serif faces as
/// Liberation Serif; every other face as Liberation Sans.
/// A CSS family list (Family's result) is classed by its first name.
pub(crate) fn face_class(face: &str) -> MetricClass {
    let first = strings::cut(face, ",").0;
    let f = ascii::lower(strings::trim(strings::trim_space(first), "'\""));
    match f.as_str() {
        "" | "calibri" | "carlito" => MetricClass::Calibri,
        f if f.starts_with("calibri ") => MetricClass::Calibri,
        "georgia" | "cambria" | "caladea" | "book antiqua" => MetricClass::Serif,
        f if f.contains("times")
            || (f.contains("serif") && !f.contains("sans"))
            || f.contains("garamond") =>
        {
            MetricClass::Serif
        }
        _ => MetricClass::Sans,
    }
}

/// Family returns the CSS font-family list for a face: the face itself,
/// then the metric-compatible open face the renderer measures with,
/// then the generic family, so a viewer without the face draws text of
/// the width the layout assumed.
pub fn family(face: &str) -> String {
    let face = strings::trim_space(face);
    let quoted = || {
        if strings::contains_any(face, " ,'\"") {
            format!("'{}'", face.replace(['\'', '"', ','], ""))
        } else {
            face.to_string()
        }
    };
    match face_class(face) {
        MetricClass::Calibri if face.is_empty() || ascii::equal_fold(face, "calibri") => {
            "Calibri, Carlito, sans-serif".to_string()
        }
        MetricClass::Calibri => quoted() + ", Calibri, Carlito, sans-serif",
        MetricClass::Serif => quoted() + ", 'Times New Roman', 'Liberation Serif', serif",
        MetricClass::Sans if ascii::equal_fold(face, "arial") => {
            "Arial, 'Liberation Sans', Helvetica, sans-serif".to_string()
        }
        MetricClass::Sans => quoted() + ", Arial, 'Liberation Sans', sans-serif",
    }
}

/// RuneWidth returns the advance of r in ems in a face, weight and
/// slant: the advance of the glyph the renderer draws for it
/// (glyphFor: the face's font, else the fallback by coverage), a tab
/// four spaces, and 0 for a character no embedded font has.
pub fn rune_width(face: &str, bold: bool, italic: bool, r: char) -> f64 {
    class_width(face_class(face), bold, italic, r)
}

/// class_width is rune_width in a face of a class.
fn class_width(class: MetricClass, bold: bool, italic: bool, r: char) -> f64 {
    if r == '\t' {
        return 4.0 * class_width(class, bold, italic, ' ');
    }
    match glyph_for(class, bold, italic, r) {
        Some((f, g)) => f.advance(g) as f64 / f.units_per_em() as f64,
        None => 0.0,
    }
}

/// TextWidth returns the width of s in points at size points.
pub fn text_width(face: &str, bold: bool, italic: bool, size: f64, s: &str) -> f64 {
    let class = face_class(face);
    let mut w = 0.0;
    for r in s.chars() {
        w += class_width(class, bold, italic, r);
    }
    w * size
}
