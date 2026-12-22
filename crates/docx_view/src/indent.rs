use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// indentSide is one of a w:ind's three indents (start margin, end
/// margin, first line) as read shows it: the CSS property, the twips
/// attributes that state it (the transitional name first, then the
/// strict one) and the character-unit attributes that override them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct IndentSide {
    pub(crate) css: String,
    pub(crate) twips: [String; 2],
    pub(crate) chars: Vec<i64>,
}

/// indentSides are the w:ind indents read shows (ECMA-376 Part 1
/// §17.3.1.12): w:left and w:start name the same start margin, w:right
/// and w:end the same end margin; w:firstLine and w:hanging are the
/// first line's offset, w:hanging winning when both are given. A
/// nonzero character-unit attribute (w:leftChars or w:startChars,
/// w:rightChars or w:endChars, w:firstLineChars or w:hangingChars)
/// overrides the twips of its indent; zero leaves the twips in effect,
/// which is how Word cancels a style's character indent.
// PORT: the Go variable indentSides (indent.go:29); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn indent_sides() -> [IndentSide; 3] {
    todo!()
}

/// indentCharsNames are the character-unit attributes a w:ind may hold:
/// each is resolved under its first name, and w:startChars and
/// w:endChars, the strict names of w:leftChars and w:rightChars, count
/// as them ("" for none).
pub(crate) static INDENT_CHARS_NAMES: [[&'static str; 2]; 4] = [
    ["leftChars", "startChars"],
    ["rightChars", "endChars"],
    ["firstLineChars", ""],
    ["hangingChars", ""],
];

/// indentState is the paragraph indent a cascade of property layers
/// (document defaults, the style chain, the paragraph's own) gives,
/// attribute by attribute: each indent's CSS value from the last layer
/// that states it in twips ("" when that layer's value cannot be read
/// faithfully: w:left and w:start both given and different), and each
/// character-unit attribute's value, in hundredths of a character, from
/// the last layer stating it (zero: the twips are in effect).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct IndentState {
    pub(crate) twips: [String; 3],
    pub(crate) chars: [i64; 4],
}

impl IndentState {
    /// add applies w:ind element ind, one layer of the cascade, to st.
    pub(crate) fn add(&mut self, ind: impl Into<Option<Node>>) {
        todo!()
    }
}

/// indentTwipsCSS returns the CSS value w:ind element ind states in
/// twips for indentSides[i], and false when it states none. The first
/// line's offset is w:hanging (shown negative, a zero as -0pt) when
/// that is given, else w:firstLine; a margin is w:left or w:start,
/// "" when both are given and differ.
pub(crate) fn indent_twips_css(ind: impl Into<Option<Node>>, i: i64) -> Option<String> {
    todo!()
}

impl IndentState {
    /// declare sets m's indent declarations from st: an indent whose
    /// character-unit form is in effect is left out (its length depends on
    /// the font's character width, which read does not derive), as is one
    /// no layer states in a form read can show.
    pub(crate) fn declare(&self, m: &mut std::collections::BTreeMap<String, String>) {
        todo!()
    }

    /// charsFor reports whether a nonzero character-unit attribute of side
    /// is in effect in st.
    pub(crate) fn chars_for(&self, side: &IndentSide) -> bool {
        todo!()
    }
}

/// indentCharsKeys are the keys of data-indent-chars, by indentSides
/// index: the start margin, the end margin and the first line.
pub(crate) static INDENT_CHARS_KEYS: [&'static str; 3] = ["left", "right", "first-line"];

impl IndentState {
    /// charsAttr is the value of the data-indent-chars attribute read shows
    /// on a paragraph whose indent state is st: each indent whose
    /// character-unit form is in effect, as "key:number" joined by ";" in
    /// indentSides order, the number the stored hundredths of a character
    /// divided by 100 ("left:2;first-line:-1.5"). The first line is
    /// w:hangingChars, shown negative, when that is nonzero, else
    /// w:firstLineChars, as w:hanging wins over w:firstLine. "" when no
    /// character unit is in effect.
    pub(crate) fn chars_attr(&self) -> String {
        todo!()
    }
}

/// hundredths writes v hundredths as a decimal number, exactly: "2" for
/// 200, "1.5" for 150, "-0.05" for -5.
pub(crate) fn hundredths(v: i64) -> String {
    todo!()
}

impl Styles {
    /// paragraphCascade adds to m the paragraph CSS of the document
    /// defaults, then style id's w:basedOn chain (when has), then ppr (the
    /// paragraph's own properties, nil for none), the last setter winning;
    /// the indents resolve across the layers attribute by attribute
    /// (indentState). It returns the indent state.
    pub(crate) fn paragraph_cascade(&self, id: &str, has: bool, ppr: impl Into<Option<Node>>, m: &mut std::collections::BTreeMap<String, String>) -> IndentState {
        todo!()
    }
}
