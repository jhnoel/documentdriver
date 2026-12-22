use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Table rewrites a table part (xml its whole text) on the edited sheet
/// for e: a row edit moves or grows table@ref, autoFilter@ref and
/// sortState@ref (and sortCondition@ref) (R9); a column edit that
/// crosses the table, a delete of its header row or of its last data
/// row, and a row delete that removes it whole are *Refused. A column
/// edit wholly left of the table moves it; wholly right leaves it. The
/// output is xml itself when nothing changes. It reads the part with the
/// lexer conventions of the sheet code (no tree: the function is pure
/// over bytes) and copies every byte it does not rewrite.
pub fn table(xml: &str, e: &xlsx_formula::Edit) -> std::result::Result<String, gostd::Error> {
    todo!()
}
