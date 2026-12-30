use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// RunFormat is a run's formatting as the markup view resolves it: the
/// character style read shows (CharacterStyle, "" for none), each toggle
/// with whether a setter switched it off, the vertical alignment
/// ("superscript", "subscript", "baseline" or ""), the highlight's
/// palette name, and colour, size (twips, model.HpsMeasure) and font
/// when set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RunFormat {
    pub character_style: Cow<'static, str>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub bold_off: bool,
    pub italic_off: bool,
    pub underline_off: bool,
    pub strike_off: bool,
    pub vert: &'static str,
    pub highlight: String,
    pub color: u32,
    pub has_color: bool,
    pub size: u32,
    pub has_size: bool,
    pub font: String,
    pub has_font: bool,
}

/// run_format_of is f, with its character style, in the form other crates
/// take.
pub(crate) fn run_format_of(f: FmtState, character_style: Cow<'static, str>) -> RunFormat {
    let off = |bit: u8, on: bool| f.resets & bit != 0 && !on;
    RunFormat {
        character_style,
        bold: f.bold,
        italic: f.italic,
        underline: f.underline,
        strike: f.strike,
        bold_off: off(RESET_BOLD, f.bold),
        italic_off: off(RESET_ITALIC, f.italic),
        underline_off: off(RESET_UNDERLINE, f.underline),
        strike_off: off(RESET_STRIKE, f.strike),
        vert: match f.vert {
            VertAlign::Superscript => "superscript",
            VertAlign::Subscript => "subscript",
            VertAlign::Baseline if f.resets & RESET_BASELINE != 0 => "baseline",
            VertAlign::Baseline => "",
        },
        highlight: f.highlight,
        color: f.color,
        has_color: f.has_color,
        size: f.size,
        has_size: f.has_size,
        font: f.font,
        has_font: f.has_font,
    }
}

impl Styles {
    /// ResolvedRun is the formatting run resolves to in the markup view:
    /// document defaults, its paragraph's style, its character style and its
    /// direct properties, the last setter winning. read shows these values
    /// where it names no style, so they are what the run shows there.
    pub fn resolved_run(&self, run: Node) -> RunFormat {
        let f = self.run_format(run, false);
        run_format_of(
            f,
            self.shown_character_style(docx_model::child_w(run, "rPr")),
        )
    }

    /// cascade_of is paragraphCascade for a paragraph of style id, or of the
    /// default paragraph style when it names none (has false).
    fn cascade_of(
        &self,
        id: &str,
        has: bool,
        ppr: Option<Node>,
    ) -> (BTreeMap<String, String>, IndentState) {
        let (id, has) = if has {
            (id, true)
        } else {
            (&*self.def, self.has_def)
        };
        let mut m = BTreeMap::new();
        let st = self.paragraph_cascade(id, has, ppr, &mut m);
        (m, st)
    }

    /// InheritedParagraph is the paragraph CSS read resolves for a paragraph
    /// of style id before its own properties: the document defaults, then
    /// the style's w:basedOn chain. has false is a paragraph naming no style,
    /// which takes the default paragraph style when there is one. The map is
    /// the caller's.
    pub fn inherited_paragraph(&self, id: &str, has: bool) -> BTreeMap<String, String> {
        self.resolved_paragraph(id, has, None)
    }

    /// ResolvedParagraph is the paragraph CSS read resolves for a paragraph
    /// of style id (has as for InheritedParagraph) whose own properties are
    /// ppr (a w:pPr, nil for none): InheritedParagraph's, then ppr's, the
    /// indents resolved attribute by attribute. The map is the caller's.
    pub fn resolved_paragraph(
        &self,
        id: &str,
        has: bool,
        ppr: impl Into<Option<Node>>,
    ) -> BTreeMap<String, String> {
        self.cascade_of(id, has, ppr.into()).0
    }

    /// ResolvedIndentChars is the data-indent-chars read shows for a
    /// paragraph of style id (has as for InheritedParagraph) whose own
    /// properties are ppr (nil for none): the character-unit indents in
    /// effect, "" for none (indentState.charsAttr).
    pub fn resolved_indent_chars(
        &self,
        id: &str,
        has: bool,
        ppr: impl Into<Option<Node>>,
    ) -> String {
        self.cascade_of(id, has, ppr.into()).1.chars_attr()
    }

    /// InheritedIndentChars returns the character-unit indent attributes
    /// (leftChars, rightChars, firstLineChars, hangingChars; the strict
    /// startChars and endChars count as the first two) that a paragraph of style id (has as for
    /// InheritedParagraph) inherits nonzero from the document defaults and
    /// the style's chain: each overrides the twips form of its indent unless
    /// the paragraph's own w:ind sets it to zero.
    pub fn inherited_indent_chars(&self, id: &str, has: bool) -> Vec<String> {
        let st = self.cascade_of(id, has, None).1;
        INDENT_CHARS_NAMES
            .iter()
            .zip(st.chars)
            .filter(|(_, v)| *v != 0)
            .map(|(names, _)| names[0].to_string())
            .collect()
    }
}
