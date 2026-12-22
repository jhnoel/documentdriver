use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ShapeIDsExhausted is a page that has no free shape ID for an op's
/// new shapes (operation_failed, a limit of the document, not a tool
/// fault): new IDs are above every ID the page holds or names (ruling
/// D11), and a shape ID is an unsigned 32-bit number, so a page whose
/// highest is 4294967295 has none, and one whose highest is near it has
/// fewer than a copy of several shapes needs. No lower free ID is used
/// instead: one may be what a reference of the document still names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShapeIDsExhausted {
    /// Page is the page's address ("page2").
    pub page: String,
    /// Highest is the page's highest shape ID, held or named, nested
    /// shapes included.
    pub highest: u32,
    /// Need is how many new IDs the op needs (1, or the shapes of a copy).
    pub need: i64,
    /// By is the address of the shape that holds Highest or, when Named,
    /// of the shape whose cell or Connect row names it ("page2/s5"); the
    /// page's address when no shape does.
    pub by: String,
    /// Named is set when no shape of the page holds Highest: a reference
    /// names it.
    pub named: bool,
}

impl gostd::ErrorValue for ShapeIDsExhausted {
    fn message(&self) -> String {
        todo!()
    }
}

impl ShapeIDsExhausted {
    /// Reason returns the refusal's message: the page, its highest ID, and
    /// the shape that holds or names it.
    pub fn reason(&self) -> String {
        todo!()
    }
}

/// elemRefBy is the RefBy element of a Trigger: T names the kind of
/// sheet that refers to the trigger's cell and ID its ID.
pub(crate) const ELEM_REF_BY: &str = "RefBy";

/// pageIDs is what the allocator knows of one page part's shape IDs
/// over a transaction. It outlives the page's shape index, which writes
/// that move or remove shapes drop: held never goes down, so an ID a
/// shape of the page held earlier in the plan is never handed out
/// again, and named is scanned once, from the page as the allocator
/// first sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PageIDs {
    /// held is the highest ID a shape of the page has held in the
    /// transaction, and heldAny whether any has.
    pub(crate) held: Cell<u32>,
    pub(crate) held_any: Cell<bool>,
    /// scanned is set once named is known.
    pub(crate) scanned: Cell<bool>,
    /// named is the highest shape ID a reference of the page names
    /// (a Connect row, a Sheet.N! formula reference, a RefBy of a
    /// shape), namedAny whether any does, and namer the shape the
    /// reference belongs to.
    pub(crate) named: Cell<u32>,
    pub(crate) named_any: Cell<bool>,
    pub(crate) namer: Cell<ShapeRef>,
}

/// shapeRef is a shape by stored ID and duplicate number (the
/// address's sN and its dup); ok is false when no shape is known.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ShapeRef {
    pub(crate) id: u32,
    pub(crate) dup: i64,
    pub(crate) ok: bool,
}

impl Workspace {
    /// pageIDsFor returns the ID record of page part, made on first use.
    pub(crate) fn page_ids_for(&self, part: &str) -> Rc<PageIDs> {
        todo!()
    }
}

impl PageIDs {
    /// hold records that a shape of the page holds id.
    pub(crate) fn hold(&self, id: u32) {
        todo!()
    }

    /// name records that a reference of the page names id; namer gives the
    /// shape the reference belongs to, called only when id is a new
    /// highest.
    pub(crate) fn name(&self, id: u32, namer: &mut dyn FnMut() -> ShapeRef) {
        todo!()
    }
}

impl ShapeIndex {
    /// scanNames records in idx.ids every shape ID the page tree names:
    /// both ends of each Connect row, the Sheet.N! references of each
    /// cell formula (formula.MaxSheetRef, the scanner object.duplicate's
    /// renumbering uses), and each RefBy of a shape. A layer member names
    /// a layer index, not a shape, and a ThePage!, TheDoc! or name prefix
    /// names no shape ID.
    pub(crate) fn scan_names(&self) {
        todo!()
    }

    /// owner returns the shape n belongs to: its nearest Shape ancestor, by
    /// stored ID and duplicate number, or no shape.
    pub(crate) fn owner(&self, n: Node) -> ShapeRef {
        todo!()
    }

    /// next returns the first of need new shape IDs of page (its address,
    /// for the refusal): one more than the highest ID the page holds or
    /// names, or has held earlier in the transaction (pageIDs), or 1 when
    /// there is none. It returns a *ShapeIDsExhausted when need IDs do not
    /// fit above the highest, past any ID a deleted shape holds.
    pub(crate) fn next(&self, page: &str, need: i64) -> std::result::Result<u32, gostd::Error> {
        todo!()
    }
}
