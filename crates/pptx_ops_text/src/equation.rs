use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RefError is a placeholder's data-ref, or an entry of the delete list,
/// that names no equation of the text being replaced, or names one twice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RefError {
    /// Ref is the address as given.
    pub ref_: String,
    /// Delete is the index of the entry in the delete list, -1 for a
    /// data-ref in the html.
    pub delete: i64,
    /// Reason says what is wrong.
    pub reason: String,
}

impl gostd::ErrorValue for RefError {
    fn message(&self) -> String {
        todo!()
    }
}

/// MissingError is an html that leaves out equations of the text it
/// replaces without listing them in delete: leaving something out is
/// refused, not a deletion.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MissingError {
    /// Refs are the addresses left out, in document order.
    pub refs: Vec<String>,
}

impl gostd::ErrorValue for MissingError {
    fn message(&self) -> String {
        todo!()
    }
}

/// objChar stands for an equation in a paragraph's plain text, as in
/// docx's selectable text (docs/contract.md, section 6).
pub(crate) const OBJ_CHAR: char = '\u{fffc}';

/// eqAddress is the address of equation k of the text at the address at.
pub(crate) fn eq_address(at: &str, k: i64) -> String {
    todo!()
}

/// eqNumber returns the number of the equation ref names under the
/// address at, among n equations, or false.
pub(crate) fn eq_number(ref_: &str, at: &str, n: i64) -> Option<i64> {
    todo!()
}

/// ParseAt is Parse for the html read shows of the text at the address
/// at (the inverse of RenderAt): a placeholder whose data-ref is
/// at/equation:n is read as equation n (Run.Eq), so the body shows the
/// same as ReadBody of that text. A data-ref under another address keeps
/// it (Run.Ref), as Parse reads it.
pub fn parse_at(h: &str, at: &str) -> std::result::Result<Body, gostd::Error> {
    todo!()
}

/// resolve numbers the equation placeholders of want (Run.Ref) as the
/// equations they name among the n equations of the text at the address
/// at, and checks that each of the n is sent back exactly once or listed
/// in del, never both. It returns the numbers del lists.
///
/// ats are the names of the text: its address as read shows it first,
/// then any other name the plan gives it (an alias, $d, for an object
/// the plan made), each taking the same equation:n suffixes.
pub(crate) fn resolve(want: &Body, ats: &[String], n: i64, del: &[String]) -> std::result::Result<std::collections::BTreeMap<i64, bool>, gostd::Error> {
    todo!()
}

/// eqList returns the equations of a text body in document order (nil
/// for a nil body).
pub(crate) fn eq_list(body: impl Into<Option<Node>>) -> Vec<Node> {
    todo!()
}

/// sameEquations reports whether two lists of equations hold the same
/// equations, byte for byte, in the same order.
pub(crate) fn same_equations(a: &[Node], b: &[Node]) -> bool {
    todo!()
}

/// inOrder reports whether want sends back equations 1 to n, each once,
/// in that order.
pub(crate) fn in_order(want: &Body, n: i64) -> bool {
    todo!()
}

/// withoutEquations returns want with its equation placeholders left out
/// (want itself is not changed).
pub(crate) fn without_equations(want: &Body) -> Body {
    todo!()
}

/// renumbered returns want with its equations numbered in the order they
/// stand, from 1, as a read of the text written shows them (want itself
/// is not changed).
pub(crate) fn renumbered(want: &Body) -> Body {
    todo!()
}

/// noEquation says that an address names none of the n equations of the
/// text at the address at, naming the ones it has.
pub(crate) fn no_equation(at: &str, n: i64) -> String {
    todo!()
}

/// numberIn returns the number of the equation ref names under any of
/// the names ats, among n equations, or false.
pub(crate) fn number_in(ref_: &str, ats: &[String], n: i64) -> Option<i64> {
    todo!()
}

/// Kept returns what an html SetAt accepted for the text named ats (its
/// address first, then the plan's other names for it) does to the
/// text's equations: kept holds, in document order, the number each
/// equation of the new text had before (its placeholder's), and gone
/// the numbers del lists, in its order. Callers use it to follow an
/// equation's number through the plan's renumberings.
pub fn kept(html: &str, ats: &[String], del: &[String]) -> std::result::Result<(Vec<i64>, Vec<i64>), gostd::Error> {
    todo!()
}
