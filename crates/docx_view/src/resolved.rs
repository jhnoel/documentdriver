use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RunFormat is a run's formatting as the markup view resolves it: the
/// character style read shows (CharacterStyle, "" for none), each toggle
/// with whether a setter switched it off, the vertical alignment
/// ("superscript", "subscript", "baseline" or ""), the highlight's
/// palette name, and colour, size (twips, model.HpsMeasure) and font
/// when set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RunFormat {
    pub character_style: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub bold_off: bool,
    pub italic_off: bool,
    pub underline_off: bool,
    pub strike_off: bool,
    pub vert: String,
    pub highlight: String,
    pub color: u32,
    pub has_color: bool,
    pub size: u32,
    pub has_size: bool,
    pub font: String,
    pub has_font: bool,
}

impl Styles {
    /// ResolvedRun is the formatting run resolves to in the markup view:
    /// document defaults, its paragraph's style, its character style and its
    /// direct properties, the last setter winning. read shows these values
    /// where it names no style, so they are what the run shows there.
    pub fn resolved_run(&self, run: Node) -> RunFormat {
        todo!()
    }

    /// InheritedParagraph is the paragraph CSS read resolves for a paragraph
    /// of style id before its own properties: the document defaults, then
    /// the style's w:basedOn chain. has false is a paragraph naming no style,
    /// which takes the default paragraph style when there is one. The map is
    /// the caller's.
    pub fn inherited_paragraph(&self, id: &str, has: bool) -> std::collections::BTreeMap<String, String> {
        todo!()
    }

    /// ResolvedParagraph is the paragraph CSS read resolves for a paragraph
    /// of style id (has as for InheritedParagraph) whose own properties are
    /// ppr (a w:pPr, nil for none): InheritedParagraph's, then ppr's, the
    /// indents resolved attribute by attribute. The map is the caller's.
    pub fn resolved_paragraph(&self, id: &str, has: bool, ppr: impl Into<Option<Node>>) -> std::collections::BTreeMap<String, String> {
        todo!()
    }

    /// ResolvedIndentChars is the data-indent-chars read shows for a
    /// paragraph of style id (has as for InheritedParagraph) whose own
    /// properties are ppr (nil for none): the character-unit indents in
    /// effect, "" for none (indentState.charsAttr).
    pub fn resolved_indent_chars(&self, id: &str, has: bool, ppr: impl Into<Option<Node>>) -> String {
        todo!()
    }

    /// InheritedIndentChars returns the character-unit indent attributes
    /// (leftChars, rightChars, firstLineChars, hangingChars; the strict
    /// startChars and endChars count as the first two) that a paragraph of style id (has as for
    /// InheritedParagraph) inherits nonzero from the document defaults and
    /// the style's chain: each overrides the twips form of its indent unless
    /// the paragraph's own w:ind sets it to zero.
    pub fn inherited_indent_chars(&self, id: &str, has: bool) -> Vec<String> {
        todo!()
    }
}
