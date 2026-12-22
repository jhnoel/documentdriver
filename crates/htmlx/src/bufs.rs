use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// knownNames are the tag and attribute names the callers' markup uses
/// most, each the one string every token naming it shares: a name found
/// here costs no allocation. Any other name is a string of its own.
// PORT: the Go variable knownNames (bufs.go:8); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn known_names() -> std::collections::BTreeMap<String, String> {
    todo!()
}

/// byteBuf collects bytes: a tag or attribute name, or the characters of
/// a character reference. Its storage is reused from one to the next, and
/// String returns the shared string of a known name, so a name costs an
/// allocation only when it is not known.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ByteBuf {
    pub(crate) b: Vec<u8>,
}

impl ByteBuf {
    /// appendByte appends the byte c.
    pub(crate) fn append_byte(&mut self, c: u8) {
        todo!()
    }

    /// appendRune appends the UTF-8 encoding of r.
    pub(crate) fn append_rune(&mut self, r: char) {
        todo!()
    }

    /// appendString appends s.
    pub(crate) fn append_string(&mut self, s: &str) {
        todo!()
    }

    /// Reset empties the buffer, keeping its storage.
    pub fn reset(&mut self) {
        todo!()
    }

    /// Len returns the length of the name in bytes.
    pub fn len(&self) -> i64 {
        todo!()
    }

    /// Equal reports whether the name is s.
    pub fn equal(&self, s: &str) -> bool {
        todo!()
    }

    /// String returns the name: the shared string of a known name, else a
    /// new one.
    pub fn string(&self) -> String {
        todo!()
    }
}

/// textBuf collects text, typically one slice of the input: while it
/// holds only the first string written to it, String returns that
/// string itself, and only a second write copies (into storage reused
/// from one text to the next).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextBuf {
    /// the text while it is one written string
    pub(crate) s: String,
    /// the text once copied
    pub(crate) b: Vec<u8>,
    pub(crate) copied: bool,
}

impl TextBuf {
    /// spill copies the text into b, where further writes append.
    pub(crate) fn spill(&mut self) {
        todo!()
    }

    /// appendString appends s.
    pub(crate) fn append_string(&mut self, s: &str) {
        todo!()
    }

    /// appendRune appends the UTF-8 encoding of r.
    pub(crate) fn append_rune(&mut self, r: char) {
        todo!()
    }

    /// appendBytes appends a copy of p.
    pub(crate) fn append_bytes(&mut self, p: &[u8]) {
        todo!()
    }

    /// Len returns the length of the text in bytes.
    pub fn len(&self) -> i64 {
        todo!()
    }

    /// String returns the text.
    pub fn string(&self) -> String {
        todo!()
    }

    /// Reset empties the buffer, keeping its storage.
    pub fn reset(&mut self) {
        todo!()
    }
}
