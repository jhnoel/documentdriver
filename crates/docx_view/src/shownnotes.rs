use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;
use std::rc::Rc;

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
    pub(crate) set: HashSet<Node>,
    /// numbers are the numbers the render's markup shows revisions
    /// under whose id repeats (Number).
    pub(crate) numbers: Rc<RevisionNumbers>,
}

/// NotesShown returns the notes r's asides show: for each note region
/// (Region.Kind RegionNote) the w:footnote or w:endnote element holding
/// its paragraphs, each once, in region order. The asides' choice of
/// notes (surface.go's renderParts) is the only rule; a note whose body
/// renders no block has no region and is not listed.
pub fn notes_shown(r: Option<&Rendered>) -> ShownNotes {
    let mut s = ShownNotes::default();
    let Some(r) = r else { return s };
    s.numbers = r.numbers.clone();
    for g in r
        .regions
        .iter()
        .filter(|g| g.kind == RegionKind::RegionNote)
    {
        for note in g.paragraphs.iter().filter_map(|&p| note_of(p)) {
            if s.set.insert(note) {
                s.order.push(ShownNote {
                    part: g.part.clone(),
                    note,
                });
            }
        }
    }
    s
}

/// NotesShownOf renders d as agents read it (RenderAgent, the Markup
/// view, opt) and returns NotesShown of that render.
pub fn notes_shown_of(
    d: &Rc<docx_model::Document>,
    opt: &Options,
) -> std::result::Result<ShownNotes, gostd::Error> {
    let opt = &Options {
        stories_once: true, // a note is shown once, whatever refers to it
        ..opt.clone()
    };
    Ok(notes_shown(Some(&*render_agent(d, View::Markup, opt)?)))
}

impl ShownNotes {
    /// Holds reports whether n is inside one of s's notes: the nearest
    /// w:footnote or w:endnote ancestor of n (n itself included) is in s.
    /// A nil s holds nothing.
    pub fn holds(&self, n: Node) -> bool {
        note_of(n).is_some_and(|note| self.set.contains(&note))
    }
}

/// noteOf returns the nearest w:footnote or w:endnote ancestor of n, n
/// itself included, or nil when n is in no note.
pub(crate) fn note_of(n: Node) -> Option<Node> {
    std::iter::successors(Some(n), |a| a.parent())
        .find(|&a| docx_model::is_w(a, "footnote") || docx_model::is_w(a, "endnote"))
}

impl ShownNotes {
    /// Number returns the number the markup s came from shows revision rev
    /// under (ruling B46): its w:id, with "~k" when it is the kth revision
    /// with that id in read --kind revisions' order (the body, the header and
    /// footer parts the sections use, then the revisions of the notes s
    /// shows). A nil s gives the stored id.
    pub fn number(&self, rev: impl Into<Option<Node>>) -> String {
        self.numbers.of(rev)
    }
}
