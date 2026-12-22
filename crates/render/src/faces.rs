use crate::*;
use render_ttf::Font;
use std::sync::LazyLock;

/// faceFiles are the embedded fonts by family (metricClass) and style
/// (bold 1, italic 2).
pub(crate) const FACE_FILES: [[&str; 4]; 3] = [
    [
        "Carlito-Regular.ttf",
        "Carlito-Bold.ttf",
        "Carlito-Italic.ttf",
        "Carlito-BoldItalic.ttf",
    ],
    [
        "LiberationSans-Regular.ttf",
        "LiberationSans-Bold.ttf",
        "LiberationSans-Italic.ttf",
        "LiberationSans-BoldItalic.ttf",
    ],
    [
        "LiberationSerif-Regular.ttf",
        "LiberationSerif-Bold.ttf",
        "LiberationSerif-Italic.ttf",
        "LiberationSerif-BoldItalic.ttf",
    ],
];

/// fallbackFile is the font for characters the families lack.
pub(crate) const FALLBACK_FILE: &str = "DejaVuSans.ttf";

/// Face is a parsed embedded font, None when it does not parse (the
/// embedded files are checked by a test).
type Face = Option<Font<'static>>;

/// faceSet is the parsed embedded fonts.
pub(crate) struct FaceSet {
    pub(crate) fonts: [[Face; 4]; 3],
    pub(crate) fallback: Face,
}

/// FACES is the embedded fonts, their headers parsed once, on first use;
/// the set never changes after.
pub(crate) static FACES: LazyLock<FaceSet> = LazyLock::new(|| {
    let parse = |name: &str| render_ttf::parse(render_fonts::bytes(name).ok()?).ok();
    FaceSet {
        fonts: FACE_FILES.map(|names| names.map(parse)),
        fallback: parse(FALLBACK_FILE),
    }
});

/// style is the index of a weight and slant in faceFiles.
pub(crate) fn style(bold: bool, italic: bool) -> usize {
    bold as usize | (italic as usize) << 1
}

/// glyphFor returns the font and glyph that draw r in a family, weight
/// and slant: the face's own font when it has r, else the other
/// families in the same style (Liberation Sans, Liberation Serif,
/// Carlito), else DejaVu Sans; nil when none has it. Control characters
/// and other characters with no glyph anywhere return nil.
pub(crate) fn glyph_for(
    c: MetricClass,
    bold: bool,
    italic: bool,
    r: char,
) -> Option<(&'static Font<'static>, i64)> {
    use MetricClass::*;
    let fs = &*FACES;
    let st = style(bold, italic);
    let try_ = |f: &'static Face| f.as_ref().map(|f| (f, f.index(r))).filter(|&(_, g)| g != 0);
    try_(&fs.fonts[c as usize][st])
        .or_else(|| {
            [Sans, Serif, Calibri]
                .into_iter()
                .filter(|&o| o != c)
                .find_map(|o| try_(&fs.fonts[o as usize][st]))
        })
        .or_else(|| try_(&fs.fallback))
}

/// HasGlyph reports whether some embedded font draws r for a face,
/// weight and slant (glyphFor).
pub fn has_glyph(face: &str, bold: bool, italic: bool, r: char) -> bool {
    glyph_for(face_class(face), bold, italic, r).is_some()
}
