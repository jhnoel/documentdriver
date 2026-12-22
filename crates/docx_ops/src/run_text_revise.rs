use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ReviseText is text.revise (docxdriver's revise_text).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ReviseText {
    #[tag(json = "at", default_ = "null")]
    pub at: Option<ParagraphAddress>,
    #[tag(json = "all,omitzero", doc = "The whole body, in place of at.", default_ = "false")]
    pub all: bool,
    #[tag(json = "within", default_ = "null")]
    pub within: Option<String>,
    #[tag(json = "occurrence", default_ = "null")]
    pub occurrence: Option<Whole>,
    #[tag(json = "edits")]
    pub edits: Vec<TextEdit>,
}

impl Spec for ReviseText {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTextRevise is text.revise's entry in the operation table.
// PORT: the Go variable opTextRevise (run_text_revise.go:27); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_text_revise() -> OpDef {
    todo!()
}

/// reviseRegion is one paragraph region the scope covers, in final-view
/// characters of the paragraph as the operation found it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ReviseRegion {
    pub(crate) part: String,
    pub(crate) p: Node,
    pub(crate) id: String,
    pub(crate) text: Vec<char>,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// reviseSpan is one edit's match: region, final-view range, edit index.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ReviseSpan {
    pub(crate) region: i64,
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) edit: i64,
}

/// preview quotes text, cut at 240 characters (typed.rs preview).
pub(crate) fn preview(text: &str) -> String {
    todo!()
}

/// charMatches are the non-overlapping matches of needle in text, in
/// characters.
pub(crate) fn char_matches(text: &[char], needle: &str) -> Vec<[i64; 2]> {
    todo!()
}

impl ReviseText {
    /// candidates are the paragraphs the operation may edit: at's, or (all)
    /// every paragraph of the main document part with its address (typed.rs
    /// addressable_paragraphs).
    pub(crate) fn candidates(&self, env: &Env) -> std::result::Result<Vec<ReviseRegion>, gostd::Error> {
        todo!()
    }

    /// Run makes several exact replacements inside one scope (typed.rs
    /// revise_text_typed): a paragraph (at), a match of within (in at, or in
    /// the document, with all), or the whole document (all); every edit's select is matched
    /// in the scope as it stands when the operation starts, so earlier edits
    /// never shift later ones, and edits may not overlap. Each replacement
    /// goes through the text engine as text.replace's does.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// regions resolves the scope: within's one match (occurrence picks one of
    /// several), or each candidate paragraph whole.
    pub(crate) fn regions(&self, cands: &mut [ReviseRegion], at: &str, fail: &mut dyn FnMut(&str, &str, &str, &[Rc<dyn std::any::Any>]) -> std::result::Result<(), gostd::Error>) -> std::result::Result<Vec<ReviseRegion>, gostd::Error> {
        todo!()
    }
}

impl Env {
    /// bodyStory opens a region over the main document's body (its root when
    /// it has none).
    pub(crate) fn body_story(&self) -> std::result::Result<Rc<ooxml_edit::Handle>, gostd::Error> {
        todo!()
    }
}
