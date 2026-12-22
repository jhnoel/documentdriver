use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// maxListLevel is the last level of a numbering definition (w:ilvl 0..8).
pub(crate) const MAX_LIST_LEVEL: i64 = 8;

impl Lower {
    /// listAttributes completes li, a list element n's list (its id, format
    /// and start set) with its level, data-list, data-format, data-level-text
    /// and whether its start was given.
    pub(crate) fn list_attributes(&self, n: &htmlx::Node, li: &mut List) -> std::result::Result<List, gostd::Error> {
        todo!()
    }
}

/// ListNumber reports whether s is a list number data-list may carry: a
/// w:numId as Word writes one, a decimal from 1 to 2147483647 with no
/// sign and no leading zero.
pub fn list_number(s: &str) -> bool {
    todo!()
}

/// checkLevelText checks data-level-text v of a list at level (0..8):
/// XML characters only, and the rule model.LevelTextFault states for a
/// new level text, the one list.set's levels[].label is checked by
/// (rulings B23, B26): placeholders %1 up to the list's own level; %0, a
/// deeper placeholder and a % before no digit are refused.
pub(crate) fn check_level_text(v: &str, level: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// listFormat is the number format of list element n, whose tag and type
/// give format, with data-format v: a format of w:ST_NumberFormat, on an
/// <ol> other than bullet, agreeing with a type other than "1".
pub(crate) fn list_format(n: &htmlx::Node, format: &str, v: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}
