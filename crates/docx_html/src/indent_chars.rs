use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// IndentCharsAttr is the paragraph attribute that holds character-unit
/// indents: "left:2;first-line:-1.5", read's form of w:ind's w:leftChars
/// (w:startChars), w:rightChars (w:endChars), w:firstLineChars and
/// w:hangingChars (a negative first-line), each the stored hundredths of
/// a character divided by 100.
pub const INDENT_CHARS_ATTR: &str = "data-indent-chars";

/// IndentChars is a paragraph's character-unit indents (IndentCharsAttr),
/// each in hundredths of a character: the start margin, the end margin
/// and the first line (negative for a hanging indent).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IndentChars {
    pub left: Opt<i64>,
    pub right: Opt<i64>,
    pub first_line: Opt<i64>,
}

/// AttrError is a refusal of an attribute's value, named by the
/// attribute: an operation reports it at its html field's @attribute
/// (contract §2: ops[n].html@data-indent-chars).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttrError {
    pub attr: String,
    pub msg: String,
}

impl gostd::ErrorValue for AttrError {
    fn message(&self) -> String {
        todo!()
    }
}

/// indentCharsErr is a refusal of a data-indent-chars value.
pub(crate) fn indent_chars_err(msg: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// indentCharsCSS names, for each data-indent-chars key, the paragraph
/// CSS property that states the same indent as a length.
pub(crate) static INDENT_CHARS_CSS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([("first-line", "text-indent"), ("left", "margin-left"), ("right", "margin-right")]));

/// ParseIndentChars parses a data-indent-chars value: one or more
/// "key:number" separated by ";" (a trailing ";" and spaces around each
/// part allowed), the keys left, right and first-line each at most once,
/// the number a decimal of at most two fraction digits (hundredths of a
/// character, w:leftChars's unit) within the 32-bit range Word stores.
pub fn parse_indent_chars(s: &str) -> std::result::Result<IndentChars, gostd::Error> {
    todo!()
}

/// parseHundredths parses -?[0-9]+(\.[0-9]{1,2})? as hundredths, false
/// for anything else or a value outside the 32-bit range.
pub(crate) fn parse_hundredths(s: &str) -> Option<i64> {
    todo!()
}

/// checkIndentChars checks a paragraph's data-indent-chars value s
/// against its inline style css (checked by ParagraphProperties; ""
/// for none): the value parses, and no indent is given both ways, in
/// characters and as a length.
pub(crate) fn check_indent_chars(s: &str, css: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// indentCharsInto adds to the w:ind attributes indent (by name) those
/// of ic, each named as side names it (model.Side: w:startChars in a
/// Strict part): a first line of zero or more is w:firstLineChars, a
/// negative one w:hangingChars of its magnitude.
pub(crate) fn indent_chars_into(indent: &mut std::collections::BTreeMap<String, i64>, ic: IndentChars, side: &mut dyn FnMut(&str) -> String) {
    todo!()
}
