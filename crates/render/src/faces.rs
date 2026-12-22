use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// faceFiles are the embedded fonts by family (metricClass) and style
/// (bold 1, italic 2).
// PORT: the Go variable faceFiles (faces.go:12); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn face_files() -> [[String; 4]; 3] {
    todo!()
}

/// fallbackFile is the font for characters the families lack.
pub(crate) const FALLBACK_FILE: &str = "DejaVuSans.ttf";

/// faceSet is the parsed embedded fonts.
#[derive(Clone)]
pub(crate) struct FaceSet {
    pub(crate) fonts: [[Rc<render_ttf::Font>; 4]; 3],
    pub(crate) fallback: Option<Rc<render_ttf::Font>>,
}

/// loadFaces parses the embedded fonts' headers once, on first use; the
/// set never changes after. A font that does not parse is left nil (the
/// embedded files are checked by TestEmbeddedFonts).
// PORT: the Go variable loadFaces (faces.go:30); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn load_faces() -> Rc<dyn Fn() -> FaceSet> {
    todo!()
}

/// style is the index of a weight and slant in faceFiles.
pub(crate) fn style(bold: bool, italic: bool) -> i64 {
    todo!()
}

/// glyphFor returns the font and glyph that draw r in a family, weight
/// and slant: the face's own font when it has r, else the other
/// families in the same style (Liberation Sans, Liberation Serif,
/// Carlito), else DejaVu Sans; nil when none has it. Control characters
/// and other characters with no glyph anywhere return nil.
pub(crate) fn glyph_for(c: MetricClass, bold: bool, italic: bool, r: char) -> (Option<Rc<render_ttf::Font>>, i64) {
    todo!()
}

/// HasGlyph reports whether some embedded font draws r for a face,
/// weight and slant (glyphFor).
pub fn has_glyph(face: &str, bold: bool, italic: bool, r: char) -> bool {
    todo!()
}
