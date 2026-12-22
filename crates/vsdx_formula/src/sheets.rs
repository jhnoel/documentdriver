use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RenumberSheets returns f with every Sheet.N! reference prefix whose
/// N is a key of ids rewritten to Sheet.ids[N]!, and whether it
/// rewrote any (object.duplicate: references inside a copy follow the
/// copy's new shape IDs). Text the lexer classifies as a string
/// literal is never touched, and every other byte is kept, so a
/// formula with no such reference comes back unchanged. foreign is
/// the first reference f makes to another sheet in a form other than
/// Sheet.N!, ThePage! or TheDoc! (a shape named by its name, such as
/// Rectangle!Width, or a stray "!", as in Pages[Page-2]!Width), or ""
/// when there is none: such a reference cannot be followed to a
/// shape ID, so the caller must not copy it blindly. It never panics.
pub fn renumber_sheets(f: &str, ids: &std::collections::BTreeMap<u32, u32>) -> (String, bool, String) {
    todo!()
}

/// MaxSheetRef returns the largest N of f's Sheet.N! reference
/// prefixes, the ones RenumberSheets rewrites (text the lexer classifies
/// as a string literal is not a reference; N past 32 bits is not a
/// shape ID), and whether f has one: the highest shape ID a formula
/// names (D11: a new shape's ID is above every ID its page names). It
/// never panics.
pub fn max_sheet_ref(f: &str) -> Option<u32> {
    todo!()
}

/// digitBang reports whether f has a "!" right after a digit, which
/// every Sheet.N! prefix has: formulas without one (most, and those
/// naming only ThePage! or TheDoc!) are not lexed.
pub(crate) fn digit_bang(f: &str) -> bool {
    todo!()
}

/// sheetPrefixID returns N of a reference prefix Sheet.N (the text
/// before "!", "Sheet" in any case, N decimal digits that fit in 32
/// bits), and whether prefix has that form.
pub(crate) fn sheet_prefix_id(prefix: &str) -> Option<u32> {
    todo!()
}
