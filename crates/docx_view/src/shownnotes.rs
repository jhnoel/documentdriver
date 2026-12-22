use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ShownNote is a footnote or endnote whose body read's aside shows: the
/// notes part it is in (as Region.Part) and its w:footnote or w:endnote
/// element.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShownNote {
    pub part: String,
    pub note: Node,
}

/// ShownNotes are the notes one render's asides show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShownNotes {
    /// Order lists them as the markup does: footnotes, then endnotes,
    /// each in the aside's order.
    pub order: Vec<ShownNote>,
    pub(crate) set: std::collections::HashMap<Node, bool>,
    /// numbers are the numbers the render's markup shows revisions
    /// under whose id repeats (Number).
    pub(crate) numbers: RevisionNumbers,
}

/// NotesShown returns the notes r's asides show: for each note region
/// (Region.Kind RegionNote) the w:footnote or w:endnote element holding
/// its paragraphs, each once, in region order. The asides' choice of
/// notes (surface.go's renderParts) is the only rule; a note whose body
/// renders no block has no region and is not listed.
pub fn notes_shown(r: Option<&Rendered>) -> ShownNotes {
    todo!()
}

/// NotesShownOf renders d as agents read it (RenderAgent, the Markup
/// view, opt) and returns NotesShown of that render.
pub fn notes_shown_of(d: &Rc<docx_model::Document>, opt: &Options) -> std::result::Result<ShownNotes, gostd::Error> {
    todo!()
}

impl ShownNotes {
    /// Holds reports whether n is inside one of s's notes: the nearest
    /// w:footnote or w:endnote ancestor of n (n itself included) is in s.
    /// A nil s holds nothing.
    pub fn holds(&self, n: Node) -> bool {
        todo!()
    }
}

/// noteOf returns the nearest w:footnote or w:endnote ancestor of n, n
/// itself included, or nil when n is in no note.
pub(crate) fn note_of(n: Node) -> Option<Node> {
    todo!()
}

impl ShownNotes {
    /// Number returns the number the markup s came from shows revision rev
    /// under (ruling B46): its w:id, with "~k" when it is the kth revision
    /// with that id in read --kind revisions' order (the body, the header and
    /// footer parts the sections use, then the revisions of the notes s
    /// shows). A nil s gives the stored id.
    pub fn number(&self, rev: impl Into<Option<Node>>) -> String {
        todo!()
    }
}
