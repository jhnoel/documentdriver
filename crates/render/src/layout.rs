use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// TextBox is text to lay out in a block: Frame maps the block's space
/// (points, y down, origin at its top-left corner, W by H) to the page;
/// Margin is left, top, right and bottom; VAlign "top", "middle" or
/// "bottom"; Background "#RRGGBB" ("" for none), filled behind the
/// text at BgOpacity (0 is read as 1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBox {
    pub frame: geom::Affine,
    pub w: f64,
    pub h: f64,
    pub margin: [f64; 4],
    pub v_align: String,
    pub paras: Vec<TextPara>,
    pub background: String,
    pub bg_opacity: f64,
}

/// TextPara is one paragraph: Align "left", "center", "right" or
/// "justify" (laid out as left), Bullet a bullet text ("" for none),
/// LineSpacing the line height as a multiple of the largest font size
/// on the line (0 for the default, 1.2) and its runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextPara {
    pub align: String,
    pub bullet: String,
    pub line_spacing: f64,
    pub runs: Vec<TextRun>,
}

/// TextRun is a stretch of text in one style, or a line break (Br):
/// Font is the face name ("" for the default face), Size in points (0
/// for DefaultTextSize), Color "#RRGGBB" ("" for black).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub br: bool,
    pub font: String,
    pub size: f64,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

/// DefaultTextSize is the size of a run whose size is not derived:
/// 12 pt, the size of Visio's default text style.
pub const DEFAULT_TEXT_SIZE: i64 = 12;

/// defaultLineSpacing is the line height as a multiple of the font
/// size when a paragraph sets none: Visio's SpLine of -120%.
pub(crate) const DEFAULT_LINE_SPACING: f64 = 1.2;

/// MaxLines bounds the lines one text box lays out.
pub const MAX_LINES: i64 = 4096;

/// piece is a run of text on a line, measured.
#[derive(Clone)]
pub(crate) struct Piece {
    pub(crate) run: Rc<TextRun>,
    pub(crate) text: String,
    pub(crate) width: f64,
}

/// textLine is one laid-out line.
///
/// (Go: `textLine`)
#[derive(Clone)]
pub(crate) struct TextLineInner {
    pub(crate) pieces: Vec<Piece>,
    pub(crate) width: f64,
    pub(crate) size: f64,
    pub(crate) para: Rc<TextPara>,
}

/// runSize returns a run's size, DefaultTextSize when not set.
pub(crate) fn run_size(r: &TextRun) -> f64 {
    todo!()
}

/// LayoutText lays b out: each paragraph is wrapped greedily at spaces
/// (a word wider than the line is cut between characters) to the
/// block's width less its margins, using the width tables (Carlito,
/// Liberation Sans or Liberation Serif metrics: an estimate of the
/// viewer's real font, so a line may end a word early or late), then
/// aligned in the block. It returns the text items and the strokes of
/// underlines and strikes, in page space, and notes on what it cut.
pub fn layout_text(b: &TextBox) -> (Vec<Item>, Vec<String>) {
    todo!()
}

/// lineStart returns where line l of b is anchored: the x of its
/// anchor, the anchor ("start", "middle" or "end") and the x its text
/// starts at, for a line avail wide between the margins.
pub(crate) fn line_start(b: &TextBox, l: &TextLineInner, avail: f64) -> (f64, String, f64) {
    todo!()
}

/// textBackground returns the fill of b's text background: the box
/// around its laid-out lines (from top, total high, each line from its
/// start to its width) grown by the block's margins and kept inside
/// the block, in b.Background at b.BgOpacity, marked data-role
/// text-background. Visio fills the text's own box with the margins
/// around it, not the whole block (docs/vsdx-design.md, Text blocks).
pub(crate) fn text_background(b: &TextBox, lines: &[TextLineInner], avail: f64, top: f64, total: f64) -> Item {
    todo!()
}

/// lineHeight returns a line's height: its largest size times the
/// paragraph's line spacing.
pub(crate) fn line_height(l: &TextLineInner) -> f64 {
    todo!()
}

/// word is a breakable unit: a word and the spaces after it, possibly
/// in several runs.
#[derive(Clone, Default)]
pub(crate) struct Word {
    pub(crate) pieces: Vec<Piece>,
    /// without trailing spaces
    pub(crate) width: f64,
    /// width of the trailing spaces
    pub(crate) space: f64,
}

/// wrapPara breaks a paragraph into lines no wider than avail.
pub(crate) fn wrap_para(p: &Rc<TextPara>, avail: f64) -> Vec<TextLineInner> {
    todo!()
}

/// splitWords cuts a paragraph's runs into words (each with its
/// trailing spaces); breaks[i] is true when a line break comes before
/// word i.
pub(crate) fn split_words(p: &TextPara) -> (Vec<Word>, Vec<bool>) {
    todo!()
}

/// splitLong cuts a word wider than avail into words that fit, between
/// characters (at least one character each).
pub(crate) fn split_long(w: &Word, avail: f64) -> Vec<Word> {
    todo!()
}
