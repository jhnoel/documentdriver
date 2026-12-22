use crate::*;
use gostd::bail;

/// ContentKind is the kind of content a new cell holds.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ContentKind {
    #[default]
    /// ContentEmpty is a style-only cell (<c r s/>).
    ContentEmpty = 0,
    /// ContentNumber is a number: <v> with no t (Num, finite).
    ContentNumber = 1,
    /// ContentString is text, written inline (decision 11): t="inlineStr"
    /// and <is><t>, never a shared string.
    ContentString = 2,
    /// ContentBool is t="b" and <v>1</v> or <v>0</v>.
    ContentBool = 3,
    /// ContentError is t="e" and the error literal in <v> (Text).
    ContentError = 4,
    /// ContentFormula is <f> with the stored formula (Formula) and no <v>
    /// and no t (E1): the tool never writes a value it computed.
    ContentFormula = 5,
}

/// Content is what a new cell holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    pub kind: ContentKind,
    /// Num is a ContentNumber's value.
    pub num: f64,
    /// Text is a ContentString's text (unescaped: the renderer applies the
    /// _xHHHH_ escapes) or a ContentError's literal.
    pub text: String,
    /// Bool is a ContentBool's value.
    pub bool: bool,
    /// Formula is a ContentFormula's stored text (formula.Store's output;
    /// no leading "=").
    pub formula: String,
}

/// RenderCell returns the <c> element for (row, col) with style s (0
/// writes no s) holding c, written with prefix (Sheet.Prefix: "" or
/// "x:"), for SetCell. It is pure.
///
/// Rules (chunk K2):
///   - r is always written (A1, no "$"); attributes in the order r, s, t.
///   - Numbers: <v> holds model.FormatNumber(Num) (the shortest
///     round-trip form); NaN and infinities are an error.
///   - Strings: t="inlineStr", <is><t>text</t></is>; xml:space="preserve"
///     on <t> when the text starts or ends with whitespace (space, tab,
///     newline) or holds a newline; C0 controls other than tab and
///     newline (carriage return included, as Excel writes it) and
///     U+FFFE, U+FFFF are written _xHHHH_ (upper-case hex), and a literal "_xHHHH_" in the text is
///     written with its underscore escaped (_x005F_xHHHH_), so that
///     sheet.UnescapeX gives the text back. Text longer than
///     model.MaxText UTF-16 units is an error.
///   - Booleans: t="b", <v>1</v> or <v>0</v>. Errors: t="e", <v>#N/A</v>
///     (Text must be one of Excel's error literals: an error otherwise).
///   - Formulas: <f>text</f> only: no <v>, no t (E1); Formula longer than
///     model.MaxFormula is an error.
///   - ContentEmpty: <c r s/>; with s 0 it is an error (no cell to write:
///     the caller deletes the cell instead).
///
/// Every byte comes from one splice.Writer, so the result is well formed
/// by construction; SetCell scans it again.
pub fn render_cell(prefix: &str, row: i64, col: i64, style: i64, c: &Content) -> gostd::Result<String> {
    if row < 1 || row > xlsx_formula::MAX_ROWS || col < 1 || col > xlsx_formula::MAX_COLS || style < 0 {
        bail!("invalid cell coordinates or style");
    }
    let mut w = ooxml_splice::Writer::default();
    let name = |local: &str| format!("{prefix}{local}");
    w.start(&name("c"));
    w.attr("r", &xlsx_model::cell_key(row, col));
    if style != 0 {
        w.attr("s", &style.to_string());
    }
    match c.kind {
        ContentKind::ContentEmpty => {
            if style == 0 {
                bail!("empty cell has no style");
            }
        }
        ContentKind::ContentNumber => {
            if !c.num.is_finite() {
                bail!("cell number is not finite");
            }
            w.start(&name("v"));
            w.text(&xlsx_model::format_number(c.num));
            w.end();
        }
        ContentKind::ContentString => {
            if xlsx_model::text_len(&c.text, xlsx_model::MAX_TEXT) > xlsx_model::MAX_TEXT {
                bail!("invalid or overlong cell text");
            }
            w.attr("t", "inlineStr");
            w.start(&name("is"));
            w.start(&name("t"));
            let edge = [' ', '\t', '\n'];
            if c.text.contains('\n') || c.text.starts_with(edge) || c.text.ends_with(edge) {
                w.attr("xml:space", "preserve");
            }
            w.text(&xlsx_sml::escape_x(&c.text));
            w.end();
            w.end();
        }
        ContentKind::ContentBool => {
            w.attr("t", "b");
            w.start(&name("v"));
            w.text(if c.bool { "1" } else { "0" });
            w.end();
        }
        ContentKind::ContentError => {
            if !matches!(c.text.as_str(), "#NULL!" | "#DIV/0!" | "#VALUE!" | "#REF!" | "#NAME?" | "#NUM!" | "#N/A" | "#GETTING_DATA") {
                bail!("invalid cell error {}", gostd::fmt::q(&c.text));
            }
            w.attr("t", "e");
            w.start(&name("v"));
            w.text(&c.text);
            w.end();
        }
        ContentKind::ContentFormula => {
            if xlsx_model::text_len(&c.formula, xlsx_model::MAX_FORMULA) > xlsx_model::MAX_FORMULA {
                bail!("formula is too long");
            }
            w.start(&name("f"));
            w.text(&c.formula);
            w.end();
        }
    }
    w.end();
    w.string()
}
