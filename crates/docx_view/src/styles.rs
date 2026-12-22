use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CSS is the preview stylesheet docxdriver 0.5.2 ships with the HTML
/// projection (html/styles.rs CSS), scoped to a .docxdriver container.
pub const CSS: &str = ".docxdriver { font-family: Calibri, Arial, sans-serif; line-height: 1.2; color: #111; }\n.docxdriver p, .docxdriver h1, .docxdriver h2, .docxdriver h3, .docxdriver h4, .docxdriver h5, .docxdriver h6 { white-space: pre-wrap; tab-size: 4; min-height: 1em; }\n.docxdriver p { margin: 0 0 .6em; }\n.docxdriver table { border-collapse: collapse; max-width: 100%; }\n.docxdriver td, .docxdriver th { border: 1px solid #aaa; padding: .3em .5em; vertical-align: top; }\n.docxdriver img { max-width: 100%; }\n.docxdriver ins { color: #067a35; text-decoration: underline; }\n.docxdriver del { color: #b32323; text-decoration: line-through; }\n.docxdriver [data-format-change] { background: #fff1b8; }\n.docxdriver [data-field] { background: #f2f4f7; }\n.docxdriver ol, .docxdriver ul { padding-left: 2em; }\n.docxdriver li > p { margin-bottom: .25em; }\n.docxdriver [data-marker]::marker { content: attr(data-marker) \" \"; }\n.docxdriver aside { border-top: 1px solid #ddd; margin-top: 1em; font-size: .9em; }\n.docxdriver [data-break=\"page\"] { break-after: page; }\n.docxdriver [data-break=\"column\"] { break-after: column; }\n.docxdriver header, .docxdriver footer { color: #555; }\n";

/// vertAlign is a run's w:vertAlign as the projection shows it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum VertAlign {
    #[default]
    Baseline = 0,
    Superscript = 1,
    Subscript = 2,
}

impl VertAlign {
    /// tag returns the HTML tag for a vertical alignment, sup or sub.
    pub(crate) fn tag(self) -> String {
        todo!()
    }
}

/// The reset bits of fmtState.resets: an explicitly disabled property.
pub(crate) const RESET_BOLD: i64 = 1;

pub(crate) const RESET_ITALIC: i64 = 2;

pub(crate) const RESET_UNDERLINE: i64 = 4;

pub(crate) const RESET_STRIKE: i64 = 8;

pub(crate) const RESET_BASELINE: i64 = 16;

/// fmtState is a character's formatting as the projection renders it
/// (docxdriver's html::Fmt). It is comparable.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FmtState {
    pub(crate) character_style: String,
    pub(crate) resets: u8,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) strike: bool,
    pub(crate) vert: VertAlign,
    /// palette name, "" for none
    pub(crate) highlight: String,
    pub(crate) color: u32,
    pub(crate) has_color: bool,
    /// twips (model.HpsMeasure)
    pub(crate) size: u32,
    pub(crate) has_size: bool,
    pub(crate) font: String,
    pub(crate) has_font: bool,
}

/// highlights is the ST_HighlightColor palette and the CSS color reads write
/// for each entry, in docxdriver's order.
pub(crate) static HIGHLIGHTS: &'static [(&'static str, &'static str,)] = &[
    ("black", "#000000",),
    ("blue", "#0000FF",),
    ("cyan", "#00FFFF",),
    ("green", "#00FF00",),
    ("magenta", "#FF00FF",),
    ("red", "#FF0000",),
    ("yellow", "#FFFF00",),
    ("white", "#FFFFFF",),
    ("darkBlue", "#000080",),
    ("darkCyan", "#008080",),
    ("darkGreen", "#008000",),
    ("darkMagenta", "#800080",),
    ("darkRed", "#800000",),
    ("darkYellow", "#808000",),
    ("darkGray", "#808080",),
    ("lightGray", "#C0C0C0",),
    ("none", "transparent",),
];

/// highlightCSS returns the CSS color for highlight palette name, or empty when unknown.
pub(crate) fn highlight_css(name: &str) -> String {
    todo!()
}

/// isHighlight reports whether name is a known highlight palette name.
pub(crate) fn is_highlight(name: &str) -> bool {
    todo!()
}

/// formatFloat writes f as Rust's f64 Display does: the shortest digits
/// that read back as f, never in exponent form.
pub(crate) fn format_float(f: f64) -> String {
    todo!()
}

/// rustTrim trims Unicode white space, as Rust's str::trim.
pub(crate) fn rust_trim(s: &str) -> String {
    todo!()
}

/// isControl is Rust's char::is_control (general category Cc).
pub(crate) fn is_control(r: char) -> bool {
    todo!()
}

/// parseRustF64 parses s as Rust's str::parse::<f64> does: decimal or
/// exponent notation with an optional sign, or inf, infinity and nan in any
/// case. Go's hexadecimal and underscore forms are refused.
pub(crate) fn parse_rust_f64(s: &str) -> Option<f64> {
    todo!()
}

/// parseFontFamily validates a font family name: quotes trimmed, at most
/// 127 bytes, no control characters or CSS/markup delimiters.
pub(crate) fn parse_font_family(v: &str) -> Option<String> {
    todo!()
}

/// inlineCSS is the inline style a run with f carries beyond its tags.
pub(crate) fn inline_css(f: &FmtState) -> String {
    todo!()
}

/// hex6 formats v as at least six uppercase hex digits.
pub(crate) fn hex6(v: u32) -> String {
    todo!()
}

/// withoutInheritedCSS drops the run properties the paragraph already gives
/// its content; a font size stays on super- and subscript text.
pub(crate) fn without_inherited_css(f: &mut FmtState, in_: &InheritFmt) -> FmtState {
    todo!()
}

/// cssString writes a declaration map in key order.
pub(crate) fn css_string(m: &std::collections::BTreeMap<String, String>) -> String {
    todo!()
}

/// Styles is the styles part's cascade: document defaults, style chains by
/// w:basedOn, and the CSS each yields (docxdriver's styles::Styles).
#[derive(Clone, Default)]
pub struct Styles {
    pub(crate) x: Option<Rc<docx_model::XML>>,
    pub(crate) nodes: std::collections::BTreeMap<String, Node>,
    /// def is the default paragraph style, if any.
    pub(crate) def: String,
    pub(crate) has_def: bool,
    /// Document defaults: the w:pPrDefault/w:pPr and w:rPrDefault/w:rPr.
    pub(crate) p_default: Option<Node>,
    pub(crate) r_default: Option<Node>,
    pub(crate) chains: RefCell<std::collections::BTreeMap<String, Vec<Node>>>,
    pub(crate) run_fmt: RefCell<std::collections::HashMap<RunKey, FmtState>>,
    /// fmtMemo is runFormat by value: the formatting of a run is fixed by
    /// its paragraph's style, its character style and the bytes of its
    /// property bag (fmtKey), and most runs of a document share a few.
    pub(crate) fmt_memo: RefCell<std::collections::BTreeMap<FmtKey, std::collections::BTreeMap<String, FmtState>>>,
    /// catalog are the resolved style declarations (catalogDecls).
    pub(crate) catalog: RefCell<std::collections::BTreeMap<String, CatalogEntry>>,
    /// charProps are the run properties of each character style's chain
    /// (characterProps).
    pub(crate) char_props: RefCell<std::collections::BTreeMap<String, RunProps>>,
    /// pkg takes the notes on run property values read cannot show
    /// (noteBad), noted the values already noted.
    pub(crate) pkg: Option<Rc<docx_model::Package>>,
    pub(crate) noted: RefCell<std::collections::HashMap<Node, bool>>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RunKey {
    pub(crate) run: Node,
    pub(crate) original: bool,
}

/// fmtKey is what runFormat reads besides the bytes of the run's w:rPr:
/// the view, the paragraph style (and whether the run is in a paragraph
/// with one) and the character style. Everything else runFormat reads
/// from the w:rPr goes by local names and attribute values, which its
/// bytes fix; only the w:rStyle lookup is namespace-aware, so the
/// character style is in the key itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FmtKey {
    pub(crate) original: bool,
    pub(crate) in_para: bool,
    pub(crate) has_p_style: bool,
    pub(crate) has_r_pr: bool,
    pub(crate) has_r_style: bool,
    pub(crate) p_style: String,
    pub(crate) r_style: String,
}

/// LoadStyles reads the styles part beside the main document part. A part
/// that is absent or not well formed gives an empty cascade.
pub fn load_styles(pkg: &Rc<docx_model::Package>) -> Rc<Styles> {
    todo!()
}

impl Styles {
    /// DefaultParagraphStyle is the paragraph style marked w:default, which
    /// unstyled paragraphs use.
    pub fn default_paragraph_style(&self) -> Option<String> {
        todo!()
    }

    /// paragraphStyle is the paragraph's style id, or the default style.
    pub(crate) fn paragraph_style(&self, p: Node, original: bool) -> Option<String> {
        todo!()
    }

    /// chain returns the style elements of id's w:basedOn chain, base first.
    pub(crate) fn chain(&self, id: &str) -> Vec<Node> {
        todo!()
    }

    /// applyChain adds style id's chain CSS to m, paragraph or run as run
    /// selects. A paragraph's resolved CSS goes through paragraphCascade,
    /// which also resolves the indents.
    pub(crate) fn apply_chain(&self, id: &str, has: bool, run: bool, m: &mut std::collections::BTreeMap<String, String>) {
        todo!()
    }

    /// defaults adds document default paragraph or run CSS to m: the stored
    /// w:docDefaults of the styles part, and nothing when the document has no
    /// styles part or no defaults there (no value is substituted for one the
    /// document does not store; ruling B24). A paragraph's resolved CSS goes
    /// through paragraphCascade, which also resolves the indents.
    pub(crate) fn defaults(&self, run: bool, m: &mut std::collections::BTreeMap<String, String>) {
        todo!()
    }

    /// paragraphDecls is the paragraph's resolved paragraph declarations,
    /// and the data-indent-chars read shows for it ("" for none).
    pub(crate) fn paragraph_decls(&self, p: Node, original: bool) -> (std::collections::BTreeMap<String, String>, String) {
        todo!()
    }

    /// Catalog is the resolved CSS of every style, keyed by style id. It resolves
    /// them in id order: resolving a style records the read notes on its values
    /// (noteBad), and a read lists its notes in the order they were recorded.
    pub fn catalog(&self) -> std::collections::BTreeMap<String, String> {
        todo!()
    }

    /// runFormat is the run's resolved formatting: document defaults, its
    /// paragraph's style, its character style and its direct properties. CSS
    /// the projection cannot carry gives no formatting at all, as in docxdriver.
    pub(crate) fn run_format(&self, run: Node, original: bool) -> FmtState {
        todo!()
    }

    /// paragraphKey is the part of a run's fmtKey its paragraph fixes: the
    /// view, whether the run is in a paragraph and that paragraph's style.
    pub(crate) fn paragraph_key(&self, run: Node, original: bool) -> FmtKey {
        todo!()
    }

    /// paragraphRunProps adds to r the run properties a run gets before its
    /// own: the document defaults, then its paragraph's style chain (key).
    pub(crate) fn paragraph_run_props(&self, key: &FmtKey, r: &mut RunProps) {
        todo!()
    }

    /// resolveRunFormat computes runFormat for a run with key and property
    /// bag rpr (nil when it has none): document defaults, the paragraph's
    /// style, the character style and the direct properties, in that order.
    pub(crate) fn resolve_run_format(&self, key: &FmtKey, rpr: impl Into<Option<Node>>) -> FmtState {
        todo!()
    }

    /// characterProps is the run properties style id's chain sets, base
    /// first, memoised: what the style's catalog CSS gives a span.
    pub(crate) fn character_props(&self, id: &str) -> RunProps {
        todo!()
    }

    /// collectRun adds the run properties of the w:rPr p to r
    /// (collectRunProps), noting the values it leaves out (noteBad).
    pub(crate) fn collect_run(&self, p: Node, r: &mut RunProps) {
        todo!()
    }

    /// noteBad records one read note for each run property of the w:rPr p
    /// whose value read cannot show (model.BadRunValue), at the part that
    /// holds it (the main document part for a private copy): the value is
    /// left out and the text shows what it inherits.
    pub(crate) fn note_bad(&self, p: Node) {
        todo!()
    }

    /// runChain adds the run properties of style id's chain to r, base first.
    pub(crate) fn run_chain(&self, id: &str, has: bool, r: &mut RunProps) {
        todo!()
    }
}

pub(crate) static OFF_VALUES: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([("0", true), ("false", true), ("off", true)]));

/// isHexByte reports whether c is a hexadecimal digit.
pub(crate) fn is_hex_byte(c: u8) -> bool {
    todo!()
}

/// allHex reports whether every byte of v is a hexadecimal digit.
pub(crate) fn all_hex(v: &str) -> bool {
    todo!()
}

/// localName returns n's local name, or empty for a non-element.
pub(crate) fn local_name(n: impl Into<Option<Node>>) -> String {
    todo!()
}

/// collectCSS adds the CSS of property container p (a w:rPr when run, else
/// a w:pPr) to m.
pub(crate) fn collect_css(p: Node, run: bool, m: &mut std::collections::BTreeMap<String, String>) {
    todo!()
}

/// collectRunCSS adds run property n's CSS for name and val to m. A
/// value read cannot show (model.BadRunValue) adds nothing.
pub(crate) fn collect_run_css(n: impl Into<Option<Node>>, name: &str, val: &str, m: &mut std::collections::BTreeMap<String, String>) {
    todo!()
}

/// collectParagraphCSS adds paragraph property n's CSS for name and val
/// to m. An alignment of start or end, Strict's names of left and right
/// (model.SideOf), shows as left or right, as w:start shows as a left
/// margin. The indents (w:ind) resolve across the cascade's layers, not one
/// layer at a time: paragraphCascade declares them.
pub(crate) fn collect_paragraph_css(n: impl Into<Option<Node>>, name: &str, val: &str, m: &mut std::collections::BTreeMap<String, String>) {
    todo!()
}

impl Styles {
    /// shownCharacterStyle is the character style read shows for a run's
    /// properties rpr (nil for none): its w:rStyle when that names a declared
    /// character style, else "".
    pub(crate) fn shown_character_style(&self, rpr: impl Into<Option<Node>>) -> String {
        todo!()
    }

    /// projectRun renders direct properties separately from named styles.
    /// Where the markup has no style reference, retain the resolved values.
    /// In a paragraph whose markup does not carry its style's run formatting
    /// (not direct), a run with a character style also keeps what the
    /// document defaults and the paragraph's style give it, less what its
    /// character style sets: the style's span gives those.
    pub(crate) fn project_run(&self, run: Node, original: bool, direct: bool) -> FmtState {
        todo!()
    }
}
