use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// paragraphLengths are the length attributes a paragraph's html writes,
/// by element: w:spacing's (s:ST_TwipsMeasure, w:ST_SignedTwipsMeasure)
/// and w:ind's (the margins and the first line's offset).
pub(crate) static PARAGRAPH_LENGTHS: LazyLock<std::collections::BTreeMap<&'static str, std::collections::BTreeMap<&'static str, bool>>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("ind", std::collections::BTreeMap::from([
    ("end", true),
    ("firstLine", true),
    ("hanging", true),
    ("left", true),
    ("right", true),
    ("start", true),
])),
    ("spacing", std::collections::BTreeMap::from([("after", true), ("before", true), ("line", true)])),
]));

/// ParagraphLength reports whether attribute local of a paragraph
/// property element named el (w:spacing, w:ind) is a length the html
/// writes.
pub fn paragraph_length(el: &str, local: &str) -> bool {
    todo!()
}

/// ClassLengths writes the length attributes of n, a new w:spacing or
/// w:ind the html wrote in twips (html.ParagraphPropertiesIn), in the
/// form of its part's conformance class (model.NewTwips: in a Strict
/// part a universal measure in points, as Word's Strict files write
/// them; a Transitional part keeps the twips).
pub fn class_lengths(h: &ooxml_edit::Handle, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
