use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// LeafKind is what a paragraph-content element is to the text model: the
/// one taxonomy that read text, find, the segment offsets, comment anchors
/// and the edit side's span engine (internal/docx/span) all use. It is
/// decided once, here; docs/design.md ("docx read side", B8) has the table.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum LeafKind {
    #[default]
    KindUnknown = 0,
    KindWrapper = 1,
    KindText = 2,
    KindChar = 3,
    KindObject = 4,
    KindMarker = 5,
    KindProps = 6,
    KindStory = 7,
}

/// ObjectChar is the one character an object (KindObject) occupies in
/// paragraph text and offsets.
pub const OBJECT_CHAR: &str = "￼";

/// EquationChar is ObjectChar: an equation is an object.
pub const EQUATION_CHAR: &str = "￼";

pub(crate) static W_KINDS: LazyLock<std::collections::BTreeMap<&'static str, LeafKind>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("annotationRef", LeafKind::KindObject),
    ("bdo", LeafKind::KindWrapper),
    ("bookmarkEnd", LeafKind::KindMarker),
    ("bookmarkStart", LeafKind::KindMarker),
    ("br", LeafKind::KindChar),
    ("commentRangeEnd", LeafKind::KindMarker),
    ("commentRangeStart", LeafKind::KindMarker),
    ("commentReference", LeafKind::KindMarker),
    ("contentPart", LeafKind::KindObject),
    ("continuationSeparator", LeafKind::KindObject),
    ("cr", LeafKind::KindChar),
    ("customXml", LeafKind::KindWrapper),
    ("customXmlDelRangeEnd", LeafKind::KindMarker),
    ("customXmlDelRangeStart", LeafKind::KindMarker),
    ("customXmlInsRangeEnd", LeafKind::KindMarker),
    ("customXmlInsRangeStart", LeafKind::KindMarker),
    ("customXmlMoveFromRangeEnd", LeafKind::KindMarker),
    ("customXmlMoveFromRangeStart", LeafKind::KindMarker),
    ("customXmlMoveToRangeEnd", LeafKind::KindMarker),
    ("customXmlMoveToRangeStart", LeafKind::KindMarker),
    ("customXmlPr", LeafKind::KindProps),
    ("dayLong", LeafKind::KindObject),
    ("dayShort", LeafKind::KindObject),
    ("del", LeafKind::KindWrapper),
    ("delInstrText", LeafKind::KindMarker),
    ("delText", LeafKind::KindText),
    ("dir", LeafKind::KindWrapper),
    ("drawing", LeafKind::KindObject),
    ("endnoteRef", LeafKind::KindObject),
    ("endnoteReference", LeafKind::KindObject),
    ("fldChar", LeafKind::KindMarker),
    ("fldSimple", LeafKind::KindWrapper),
    ("footnoteRef", LeafKind::KindObject),
    ("footnoteReference", LeafKind::KindObject),
    ("hyperlink", LeafKind::KindWrapper),
    ("ins", LeafKind::KindWrapper),
    ("instrText", LeafKind::KindMarker),
    ("lastRenderedPageBreak", LeafKind::KindMarker),
    ("monthLong", LeafKind::KindObject),
    ("monthShort", LeafKind::KindObject),
    ("moveFrom", LeafKind::KindWrapper),
    ("moveFromRangeEnd", LeafKind::KindMarker),
    ("moveFromRangeStart", LeafKind::KindMarker),
    ("moveTo", LeafKind::KindWrapper),
    ("moveToRangeEnd", LeafKind::KindMarker),
    ("moveToRangeStart", LeafKind::KindMarker),
    ("noBreakHyphen", LeafKind::KindChar),
    ("object", LeafKind::KindObject),
    ("p", LeafKind::KindStory),
    ("pPr", LeafKind::KindProps),
    ("permEnd", LeafKind::KindMarker),
    ("permStart", LeafKind::KindMarker),
    ("pgNum", LeafKind::KindObject),
    ("pict", LeafKind::KindObject),
    ("proofErr", LeafKind::KindMarker),
    ("ptab", LeafKind::KindChar),
    ("r", LeafKind::KindWrapper),
    ("rPr", LeafKind::KindProps),
    ("rt", LeafKind::KindWrapper),
    ("ruby", LeafKind::KindWrapper),
    ("rubyBase", LeafKind::KindWrapper),
    ("rubyPr", LeafKind::KindProps),
    ("sdt", LeafKind::KindWrapper),
    ("sdtContent", LeafKind::KindWrapper),
    ("sdtEndPr", LeafKind::KindProps),
    ("sdtPr", LeafKind::KindProps),
    ("separator", LeafKind::KindObject),
    ("smartTag", LeafKind::KindWrapper),
    ("smartTagPr", LeafKind::KindProps),
    ("softHyphen", LeafKind::KindChar),
    ("sym", LeafKind::KindObject),
    ("t", LeafKind::KindText),
    ("tab", LeafKind::KindChar),
    ("yearLong", LeafKind::KindObject),
    ("yearShort", LeafKind::KindObject),
]));

/// charText is the character of each KindChar leaf.
pub(crate) static CHAR_TEXT: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("br", "\n"),
    ("cr", "\n"),
    ("noBreakHyphen", "‑"),
    ("ptab", "\t"),
    ("softHyphen", "\u{ad}"),
    ("tab", "\t"),
]));

/// Classify returns n's kind. WordprocessingML names are matched as IsW
/// does (the WordML family, Strict included, or no namespace); equations by local name in any
/// namespace; mc:AlternateContent is a wrapper whose effective branch
/// (AlternateContentBranch) counts.
pub fn classify(n: impl Into<Option<Node>>) -> LeafKind {
    todo!()
}

/// LeafText returns the text a paragraph-content element contributes as one
/// unit, and whether it does (KindText, KindChar and KindObject):
/// w:t and w:delText their character data (deleted reports w:delText, which
/// only views showing deletions show), a KindChar leaf its character, and
/// an object one U+FFFC; nothing inside such an element counts. It judges
/// the element alone; whether and how a paragraph's text counts it, by
/// where it stands, is ShownAs (B89).
pub fn leaf_text(n: impl Into<Option<Node>>) -> Option<(String, bool)> {
    todo!()
}
