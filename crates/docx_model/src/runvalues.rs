use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MinShownSizeTwips and MaxShownSizeTwips bound the w:sz values read
/// shows, as the length they store in twips (HpsMeasure): font-size from
/// 0.5pt to 100000pt.
pub const MIN_SHOWN_SIZE_TWIPS: i64 = 10;

pub const MAX_SHOWN_SIZE_TWIPS: i64 = 2000000;

/// RunFont is the font name a w:rFonts n gives the text read shows: its
/// w:ascii, else its w:hAnsi, as written. An empty name (blank, or only
/// quotes) names no font and is passed over. ok is false when n names
/// none.
pub fn run_font(n: impl Into<Option<Node>>) -> Option<String> {
    todo!()
}

/// fontShown reports whether read can show font name v as a CSS
/// font-family: at most 127 bytes once trimmed of space and quotes, no
/// control characters, none of ; < > { } \ !, no url( and not "unset".
pub(crate) fn font_shown(v: &str) -> bool {
    todo!()
}

/// BadRunValue returns, for a run property element n (a child of a
/// w:rPr) that read shows, why its value is one read cannot show: a value
/// outside its schema type, or one CSS cannot carry (a font size out of
/// range, a font name CSS cannot hold). It returns "" for a value read
/// shows and for every other element. Read and the write side's direct
/// formatting both leave a bad value out, property by property, and keep
/// the run's other properties: the text shows what it inherits.
pub fn bad_run_value(n: impl Into<Option<Node>>) -> String {
    todo!()
}

/// BadRunValueShown is how a note names a bad run property value n: its
/// element and the value, the font name for a w:rFonts.
pub fn bad_run_value_shown(n: impl Into<Option<Node>>) -> String {
    todo!()
}
