use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// HyphenChars are the characters read shows for Word's hyphen elements:
/// U+00AD for a w:softHyphen (an optional hyphen) and U+2011 for a
/// w:noBreakHyphen, as the selectable text counts them.
pub const HYPHEN_CHARS: &str = "\u{ad}‑";

/// HyphenElement returns the run content element Word stores for hyphen
/// character r (one of HyphenChars), and whether r is one: Word never
/// keeps these characters inside a w:t.
pub fn hyphen_element(r: char) -> Option<String> {
    todo!()
}

impl Builder {
    /// addText places text as the content of run, at its end: a w:t for each
    /// stretch of characters and, for each of HyphenChars, the element Word
    /// stores for it (HyphenElement).
    pub(crate) fn add_text(&self, run: impl Into<Option<Node>>, text: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
