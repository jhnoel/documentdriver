use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrOverlap is returned by Apply when two edits overlap or an edit is
    /// not a range of the source.
    pub fn err_overlap = "xmlscan: edits overlap or fall outside the source"
}

gostd::sentinel! {
    /// ErrValue is returned by EditTag when an attribute name is not an XML
    /// qualified name or a value holds a character XML cannot carry.
    pub fn err_value = "xmlscan: not an XML name or value"
}

/// Edit replaces src[Start:End] with Text (Start == End inserts).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Edit {
    pub start: i64,
    pub end: i64,
    pub text: String,
}

/// Apply returns src with edits applied. It sorts edits in place by
/// Start, then End, keeping the given order among equal ones (so several
/// insertions at one offset are written in order, before a replacement
/// that starts there). Overlapping edits, or one outside src, are
/// ErrOverlap. With no edits it returns src itself; otherwise it
/// allocates the result once. Bytes outside the edits are copied.
///
/// Apply is for sub-node edits of a small element (an attribute value, a
/// formula text); a large part's whole-node edits are a splice.Patch.
pub fn apply(src: &str, edits: &mut [Edit]) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// AttrEdit sets attribute Name to Value, or removes it when Remove.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttrEdit {
    pub name: String,
    pub value: String,
    pub remove: bool,
}

/// EditTag returns the text of tag t of src (a start or empty tag from
/// Next) with edits applied. When several edits name one attribute, the
/// last one counts. The exact byte rules:
///
///   - An existing attribute keeps its position, leading whitespace, '='
///     spelling and quote; only src[ValueStart:ValueEnd] is replaced, by
///     EscapeAttr(value, its quote).
///   - A value equal to the attribute's decoded current value changes
///     nothing.
///   - A removed attribute loses src[a.Start:a.End()], its leading
///     whitespace included; removing an absent one changes nothing.
///   - New attributes are inserted, in edits order, each as
///     ` name="value"` (always a double quote, value escaped by
///     EscapeAttr), right after the last attribute's closing quote, or
///     right after the tag name when the tag has none; whitespace before
///     the tag's '>' or "/>" stays after them.
///   - Every name must pass ValidQName and every value set ValidChars;
///     otherwise EditTag returns the tag unchanged and ErrValue.
///
/// Bytes outside the edited attributes and the insertion point are
/// copied. With nothing to change it returns the tag as a substring of src
/// (no allocation). A token that is not a start or empty tag of src is
/// ErrSyntax.
pub fn edit_tag(src: &str, t: Token, edits: &[AttrEdit]) -> std::result::Result<String, gostd::Error> {
    todo!()
}
