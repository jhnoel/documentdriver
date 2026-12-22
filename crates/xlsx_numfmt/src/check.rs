use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MaxSections is the most sections a format code has: positive,
/// negative, zero and text (ECMA-376 Part 1 §18.8.31, numFmts: "up to
/// four sections of format codes, separated by semicolons").
pub const MAX_SECTIONS: i64 = 4;

/// Check reports why format is not a format code a spreadsheet can lex,
/// or nil when it is. It checks the lexical structure the other
/// functions of this package walk (firstSection, scanSection): every
/// quoted literal is closed, every backslash escape and _ (skip width)
/// and * (repeat) mark is followed by the character it applies to, every
/// bracket group ([Red], [$-409], [h]) is closed within its section, and
/// there are at most MaxSections sections. It does not judge whether the
/// characters of a section make sense together (Excel accepts many
/// codes whose letters it shows as literals).
pub fn check(format: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// IsGeneral reports whether format is the General format code, which
/// spreadsheets match without regard to case (Classify's General): the
/// built-in format 0 (BuiltIn).
pub fn is_general(format: &str) -> bool {
    todo!()
}
