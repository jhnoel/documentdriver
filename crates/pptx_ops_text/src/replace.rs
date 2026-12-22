use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrNoMatch: the text was not found.
    pub fn err_no_match = "text not found"
}

gostd::sentinel! {
    /// ErrManyMatches: the text was found more than once and all was not
    /// set.
    pub fn err_many_matches = "text found more than once; give occurrence, or all to replace every one"
}

gostd::sentinel! {
    /// ErrCrossing: a match crosses a paragraph or line break, an
    /// equation, a field, or content in mc:AlternateContent, which a
    /// replacement in one run cannot keep.
    pub fn err_crossing = "match cannot be replaced in place"
}

/// segment kinds in the searched text.
pub(crate) const SEG_RUN: i64 = 0;

pub(crate) const SEG_BREAK: i64 = 1;

pub(crate) const SEG_PARA: i64 = 2;

pub(crate) const SEG_EQ: i64 = 3;

/// seg maps a byte range of the searched text to its source.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Seg {
    pub(crate) kind: i64,
    /// byte offset in the searched text
    pub(crate) start: i64,
    /// paragraph index
    pub(crate) para: i64,
    /// item index in the paragraph (segRun, segBreak)
    pub(crate) item: i64,
    /// length in bytes
    pub(crate) n: i64,
}

/// match is one occurrence, as (item, byte offset) of its first byte and
/// of the byte after its last, within one paragraph.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Match {
    pub(crate) para: i64,
    pub(crate) ks: i64,
    pub(crate) os: i64,
    pub(crate) ke: i64,
    pub(crate) oe: i64,
}

/// Replace returns the bytes for the range from body's first a:p to its
/// last with every match of find replaced by with (all set), or the one
/// match (all unset), and the number of matches. The text replacing a
/// match goes in the run where the match starts, keeping that run's
/// formatting; runs a match spans into are merged into it, keeping what
/// follows the match in the last one. Everything else keeps its bytes.
///
/// It fails when find is empty, is not found, is found more than once
/// without all or occurrence (which picks one match, counting from 1), or a match crosses a paragraph break, a line break, an
/// equation (U+FFFC in the searched text), a field (a:fld, whose text
/// PowerPoint regenerates) or content in mc:AlternateContent.
pub fn replace(body: Node, find: &str, with: &str, all: bool, occurrence: i64) -> std::result::Result<(Vec<u8>, i64), gostd::Error> {
    todo!()
}

/// ManyError is ErrManyMatches with the number of matches.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ManyError {
    pub find: String,
    pub matches: i64,
}

impl gostd::ErrorValue for ManyError {
    fn message(&self) -> String {
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
}

/// OccurrenceError is ErrNoMatch for an occurrence past the last match.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OccurrenceError {
    pub find: String,
    pub matches: i64,
    pub want: i64,
}

impl gostd::ErrorValue for OccurrenceError {
    fn message(&self) -> String {
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
}

/// locate maps the byte range [a, z) of the searched text to one
/// paragraph's items, failing when it crosses what a replacement cannot.
pub(crate) fn locate(segs: &[Seg], its: &[Vec<Item>], a: i64, z: i64) -> std::result::Result<Match, gostd::Error> {
    todo!()
}

/// replacePara writes paragraph p with the matches replaced, processing
/// them from last to first so that earlier offsets stay valid.
pub(crate) fn replace_para(out: &mut Vec<u8>, p: Node, its: &[Item], ms: &[Match], with: &str) {
    todo!()
}

/// writeRunText writes run r with the text of its a:t t replaced.
pub(crate) fn write_run_text(out: &mut Vec<u8>, r: Node, t: Node, s: &str) {
    todo!()
}
