use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Object is the character an object (an equation, a symbol, a drawing, a
/// note reference) counts as in a paragraph's text.
pub const OBJECT: char = '\u{fffc}';

gostd::sentinel! {
    /// ErrDiffTooLarge is a word diff whose table would pass the bound
    /// docxdriver sets (4,000,000 cells).
    pub fn err_diff_too_large = "span: word-level diff selection is too large"
}

/// Change is one difference a word diff found: old characters [A, B)
/// become new characters [C, D). A == B is an insertion, C == D a
/// deletion.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Change {
    pub a: i64,
    pub b: i64,
    pub c: i64,
    pub d: i64,
}

/// tokenKind is a character's class for the diff: word characters, white
/// space and everything else (each its own token).
pub(crate) fn token_kind(r: char) -> i64 {
    todo!()
}

/// tokens splits text into diff tokens (typed.rs diff_tokens): runs of word
/// characters, runs of white space, and every other character alone. ends
/// holds each token's end offset, after a leading 0. Each token is sliced
/// from text once, when the next token starts: appending a rune at a time
/// costs quadratic bytes on a long word.
pub(crate) fn tokens(text: &[char]) -> (Vec<String>, Vec<i64>) {
    todo!()
}

/// WordDiff returns the changes that turn old into repl, word by word
/// (typed.rs word_diff): the unmatched spans around a deterministic token
/// longest common subsequence, with changes separated only by separators
/// joined into one, so a rewritten phrase is one deletion and one
/// insertion rather than one per word. A change is never joined across an
/// object (U+FFFC), which is content the diff keeps, not a separator.
/// It returns ErrDiffTooLarge past docxdriver's bound.
pub fn word_diff(old: &[char], repl: &[char]) -> std::result::Result<Vec<Change>, gostd::Error> {
    todo!()
}

/// separators reports whether rs holds no word character and no object.
pub(crate) fn separators(rs: &[char]) -> bool {
    todo!()
}
