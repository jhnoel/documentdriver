use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Options say what Settle settles and how.
#[derive(Clone, Default)]
pub struct Options {
    /// Accept accepts the selected revisions; otherwise they are rejected.
    pub accept: bool,
    /// Select picks the revision elements to settle; nil selects all. It
    /// is asked about content wrappers (w:ins, w:del, w:moveTo,
    /// w:moveFrom), paragraph-mark and row markers, cell markers
    /// (w:cellIns, w:cellDel) and property-change records.
    pub select: Option<Rc<dyn Fn(Node) -> bool>>,
    /// Join, when set, is called before a paragraph mark's join moves
    /// absorbed's content into survivor: the workspace records the join
    /// and moves the identity (docx edit's JoinParagraphs).
    pub join: Option<Rc<dyn Fn(&ooxml_edit::Handle, Node, Node) -> std::result::Result<(), gostd::Error>>>,
    /// Moved, when set, is called when a join moves a paragraph's identity
    /// to the next paragraph (docxedit.IdentityMoves): for a private copy,
    /// whose views key paragraphs by identity.
    pub moved: Option<Rc<dyn Fn(Node, Node)>>,
    /// DropEmptiedLinks removes a w:hyperlink that settling a content
    /// wrapper inside it leaves without content (its range markers stay,
    /// in its place), and the w:rPr of a paragraph mark that settling the
    /// mark's revision or its w:rPrChange leaves empty, with its w:pPr
    /// when that is left empty too: revision.accept and revision.reject,
    /// and the views that show what they leave (docxdriver leaves the
    /// empty link and the empty mark properties). A tracked
    /// paragraph.insert creates them to hold its mark's w:ins, a tracked
    /// paragraph.delete its mark's w:del and w:rPrChange, and direct mode
    /// drops them (R9); rejecting restores the input's bytes (R2).
    pub drop_emptied_links: bool,
    /// DropEmptiedRecordProps removes, without DropEmptiedLinks, only the
    /// w:rPr of a paragraph mark that settling its w:rPrChange leaves
    /// empty, with its w:pPr when that is left empty too: the Reviser's
    /// direct mode, where an operation that swaps a mark's formatting
    /// (paragraph.delete's adopted mark, ruling B37) can empty properties
    /// the input held, which direct mode never writes (R9).
    pub drop_emptied_record_props: bool,
}

/// Scope is what Settle settles in a part: its w:body, or its root element
/// (a header, footer or note part).
pub fn scope(x: &docx_model::XML) -> Option<Node> {
    todo!()
}

gostd::sentinel! {
    /// ErrSettle wraps a tree operation that failed while settling.
    pub fn err_settle = "settle"
}

/// wrap wraps err with the settle error, preserving nil.
pub(crate) fn wrap(err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// settler is one Settle run over one part.
#[derive(Clone)]
pub(crate) struct Settler {
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) accept: bool,
    pub(crate) sel: Option<Rc<dyn Fn(Node) -> bool>>,
    pub(crate) moved: Option<Rc<dyn Fn(Node, Node)>>,
    pub(crate) join: Option<Rc<dyn Fn(&ooxml_edit::Handle, Node, Node) -> std::result::Result<(), gostd::Error>>>,
    pub(crate) count: i64,
    /// moves are the ids of settled move revisions, whose range markers
    /// go with them.
    pub(crate) moves: std::collections::BTreeMap<String, bool>,
    /// short are rows that lost a cell, padded at the end.
    pub(crate) short: Vec<Node>,
    /// dropLinks is Options.DropEmptiedLinks; links are the hyperlinks
    /// that held a settled content wrapper.
    pub(crate) drop_links: bool,
    pub(crate) links: Vec<Node>,
    /// markProps are the paragraph mark w:rPr elements that held a
    /// settled mark revision (kept when dropLinks) or w:rPrChange (kept
    /// when dropRecordProps).
    pub(crate) mark_props: Vec<Node>,
    /// paraProps are the paragraph w:pPr elements that held a settled
    /// w:pPrChange (kept when dropRecordProps).
    pub(crate) para_props: Vec<Node>,
    /// dropRecordProps is Options.DropEmptiedLinks or
    /// Options.DropEmptiedRecordProps.
    pub(crate) drop_record_props: bool,
    /// maths are the equations (m:oMath) that held a settled revision
    /// whose content went.
    pub(crate) maths: Vec<Node>,
}

impl Settler {
    /// picked reports whether this settler selects node n.
    pub(crate) fn picked(&self, n: Node) -> bool {
        todo!()
    }

    /// remove removes element n; whitespace text is left where it is.
    pub(crate) fn remove(&self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// Settle accepts or rejects the selected revisions under scope (a part's
/// w:body, or its root element for a header, footer or note part), the one
/// engine behind the projection's final and original views, revision_settle
/// and the direct mode of tracked operations (docxdriver 0.5.2's
/// accept_reject_all, accept_reject_one and accept_new_revisions, which
/// differ from each other; see docs/design.md). It returns how many
/// revisions it settled, as docxdriver counts them.
///
/// The order is docxdriver's: table rows (a row that goes takes its
/// revisions with it), content wrappers first first (then the equations
/// they left empty and, when asked, the hyperlinks they left empty), paragraph marks last
/// first (a join consumes the next paragraph), cells, property records;
/// then rows that lost a cell are padded with w:gridAfter and the range
/// markers of settled moves go. Every change goes through h, a region (a
/// story, a range, or a private copy) whose write set covers the scope.
pub fn settle(h: &Rc<ooxml_edit::Handle>, scope: impl Into<Option<Node>>, o: &Options) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

impl Settler {
    /// noteMove records a settled move revision's id.
    pub(crate) fn note_move(&mut self, rev: impl Into<Option<Node>>) {
        todo!()
    }
}

/// ancestor returns the nearest ancestor of n (excluding n) that is IsW
/// local, or nil.
pub(crate) fn ancestor(n: Node, local: &str) -> Option<Node> {
    todo!()
}

/// firstDescendant returns scope's first descendant satisfying keep, or nil.
pub(crate) fn first_descendant(scope: Node, keep: &mut dyn FnMut(Node) -> bool) -> Option<Node> {
    todo!()
}

impl Settler {
    /// rows settles table row insertions and deletions: the row goes on a
    /// rejected insertion or an accepted deletion (and its table with its last
    /// row), otherwise only the marker does.
    pub(crate) fn rows(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// resolveRow settles one row revision, removing the row or its marker.
    pub(crate) fn resolve_row(&self, row: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// firstWrapper returns the first selected content wrapper (not a
    /// paragraph-mark marker) inside story paragraph p, or nil.
    pub(crate) fn first_wrapper(&self, p: Node) -> Option<Node> {
        todo!()
    }

    /// content settles the content wrappers, first first, re-scanning after
    /// each: an accepted insertion or rejected deletion is unwrapped, the
    /// others go with their content. Resolving a wrapper never adds one before
    /// it, so the scan resumes at the paragraph that held it.
    pub(crate) fn content(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// resolveContent settles one content wrapper under accept or reject.
    pub(crate) fn resolve_content(&mut self, w: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// marks settles the selected paragraph-mark revisions, the last
    /// paragraph's first: a joined mark moves the paragraph's content to the
    /// front of the next paragraph, whose mark and identity win; a rejected
    /// inserted paragraph with nothing to join goes.
    pub(crate) fn marks(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// onlyProperties reports whether paragraph p holds only paragraph properties.
pub(crate) fn only_properties(p: Node) -> bool {
    todo!()
}

impl Settler {
    /// resolveMark settles one paragraph mark revision, joining paragraphs when needed.
    pub(crate) fn resolve_mark(&mut self, p: impl Into<Option<Node>>, m: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// emptiedMarkProps removes each paragraph mark w:rPr that held a settled
    /// mark revision or w:rPrChange and is still in its document with no
    /// attributes and no child elements, then its w:pPr when that is left the
    /// same way, and each paragraph w:pPr that held a settled w:pPrChange
    /// and is left empty (Options.DropEmptiedLinks, DropEmptiedRecordProps). They
    /// held the revision before settling, so an empty w:rPr or w:pPr the
    /// input had is never one of them (R4).
    pub(crate) fn emptied_mark_props(&self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// cells settles the selected tracked cell insertions and deletions: the
    /// marker sits in the cell's w:tcPr, and the cell goes on a rejected
    /// insertion or an accepted deletion.
    pub(crate) fn cells(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// rowCells returns row's cells, through content controls, but not those
/// of tables nested in them.
pub(crate) fn row_cells(row: Node) -> Vec<Node> {
    todo!()
}

impl Settler {
    /// removeCell removes a cell (and a content control holding only it); a row
    /// left without cells goes, and a table left without rows becomes an empty
    /// paragraph. A row that remains is padded at the end.
    pub(crate) fn remove_cell(&mut self, cell: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// pad raises the w:gridAfter of each row that lost a cell so that its
    /// cells and padding cover the table grid, the way Word writes a short row
    /// (revisions.rs pad_short_row).
    pub(crate) fn pad(&self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// gridValue returns child name's value, or def when it cannot be read.
pub(crate) fn grid_value(parent: impl Into<Option<Node>>, name: &str, def: i64) -> i64 {
    todo!()
}

/// attached reports whether node n is attached to a document.
pub(crate) fn attached(n: Node) -> bool {
    todo!()
}

impl Settler {
    /// padRow pads a short row's grid coverage with w:gridAfter.
    pub(crate) fn pad_row(&self, row: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// setGridAfter gives row the w:gridAfter value v, first in its w:trPr as
    /// Word writes a short row. CT_TrPrBase is a repeated choice the schema
    /// cannot place in, so the row's w:trPr is rebuilt (same name, same
    /// place) with the padding first and its other properties as they were.
    pub(crate) fn set_grid_after(&self, row: impl Into<Option<Node>>, trpr: impl Into<Option<Node>>, v: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// moveRangeMarkers are the milestones of a move's source and destination.
pub(crate) static MOVE_RANGE_MARKERS: &'static [&'static str] = &["moveFromRangeStart", "moveFromRangeEnd", "moveToRangeStart", "moveToRangeEnd"];

impl Settler {
    /// moveMarkers removes move range markers: all of them when everything is
    /// settled, else those of the settled moves.
    pub(crate) fn move_markers(&self, scope: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// wName is the qualified name of WordprocessingML attribute local on an
/// element at n: with the prefix bound to the main namespace there, or
/// unqualified when that namespace is the default one.
pub(crate) fn w_name(n: Node, local: &str) -> String {
    todo!()
}
