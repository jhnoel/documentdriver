use crate::*;
use gostd::strconv::parse_uint;
use gostd::{Error, Result};
use ooxml_tree::{Kind, Node};
use std::cell::Cell;
use std::rc::Rc;
use vsdx_vsd as vsd;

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
        format!("vsdx edit: {}", self.reason())
    }
}

impl ShapeIDsExhausted {
    /// Reason returns the refusal's message: the page, its highest ID, and
    /// the shape that holds or names it.
    pub fn reason(&self) -> String {
        let verb = if self.named { "named" } else { "held" };
        if self.need > 1 && self.highest < u32::MAX {
            return format!(
                "{} has no {} shape IDs above {} ({verb} by {})",
                self.page, self.need, self.highest, self.by
            );
        }
        format!(
            "{} has no shape ID above {} ({verb} by {})",
            self.page, self.highest, self.by
        )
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
    /// shape) or anything outside it (Workspace::named_outside), namedAny whether any does, and namer the shape the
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
        self.page_ids
            .borrow_mut()
            .entry(part.to_string())
            .or_default()
            .clone()
    }
}

impl PageIDs {
    /// hold records that a shape of the page holds id.
    pub(crate) fn hold(&self, id: u32) {
        if !self.held_any.get() || id > self.held.get() {
            self.held.set(id);
            self.held_any.set(true);
        }
    }

    /// name records that a reference of the page names id; namer gives the
    /// shape the reference belongs to, called only when id is a new
    /// highest.
    pub(crate) fn name(&self, id: u32, namer: &mut dyn FnMut() -> ShapeRef) {
        if !self.named_any.get() || id > self.named.get() {
            self.named.set(id);
            self.named_any.set(true);
            self.namer.set(namer());
        }
    }
}

impl Workspace {
    /// next_ids is idx.next for the page of address a, whose index idx is,
    /// with the IDs the rest of the drawing names on it (namedOutside).
    pub(crate) fn next_ids(&self, idx: &ShapeIndex, a: &vsd::Address, need: i64) -> Result<u32> {
        if let Some(ids) = &idx.ids
            && !ids.scanned.get()
        {
            idx.scan_names();
            if let Some(id) = self.named_outside(a.container) {
                ids.name(id, &mut ShapeRef::default);
            }
        }
        idx.next(&vsd::page_id(a.container, a.page_dup), need)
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
        let Some(ids) = &self.ids else { return };
        self.root.walk(&mut |n| {
            if n.kind() != Kind::ElementNode || !vsd::is_main(n.space()) {
                return true;
            }
            match n.local() {
                vsd::ELEM_TEXT => return false,
                vsd::ELEM_CONNECT => {
                    let from = connect_id(n, "FromSheet");
                    let to = connect_id(n, "ToSheet");
                    let end = |id: Option<u32>| ShapeRef {
                        id: id.unwrap_or(0),
                        dup: 1,
                        ok: id.is_some(),
                    };
                    if let Some(id) = from {
                        ids.name(id, &mut || end(to));
                    }
                    if let Some(id) = to {
                        ids.name(id, &mut || end(from));
                    }
                }
                vsd::ELEM_CELL => {
                    if let Some(id) = n.attr("F").and_then(|f| vsdx_formula::max_sheet_ref(&f)) {
                        ids.name(id, &mut || self.owner(n));
                    }
                }
                ELEM_REF_BY if n.attr("T").as_deref() == Some("Shape") => {
                    if let Ok(u) = parse_uint(&n.attr("ID").unwrap_or_default(), 10, 32) {
                        ids.name(u as u32, &mut || self.owner(n));
                    }
                }
                _ => {}
            }
            true
        });
        ids.scanned.set(true);
    }

    /// owner returns the shape n belongs to: its nearest Shape ancestor, by
    /// stored ID and duplicate number, or no shape.
    pub(crate) fn owner(&self, n: Node) -> ShapeRef {
        let mut at = n.parent();
        while let Some(p) = at {
            if is_elem(p, vsd::ELEM_SHAPE) {
                let Some(id) = shape_id(p) else {
                    return ShapeRef::default();
                };
                let i = self
                    .by_id
                    .borrow()
                    .get(&id)
                    .and_then(|same| same.iter().position(|s| *s == p));
                return ShapeRef {
                    id,
                    dup: i.unwrap_or(0) as i64 + 1,
                    ok: true,
                };
            }
            at = p.parent();
        }
        ShapeRef::default()
    }

    /// next returns the first of need new shape IDs of page (its address,
    /// for the refusal): one more than the highest ID the page holds or
    /// names, or has held earlier in the transaction (pageIDs), or 1 when
    /// there is none. It returns a *ShapeIDsExhausted when need IDs do not
    /// fit above the highest, past any ID a deleted shape holds.
    pub(crate) fn next(&self, page: &str, need: i64) -> Result<u32> {
        let ids = self.ids.clone().unwrap_or_default();
        if !ids.scanned.get() {
            self.scan_names();
        }
        let (mut top, mut have) = (ids.held.get(), ids.held_any.get());
        let named = ids.named_any.get() && (!have || ids.named.get() > top);
        if named {
            (top, have) = (ids.named.get(), true);
        }
        // A deleted shape holds no ID, but no new ID repeats one it holds
        // (hunt3 finding 1): the run steps past them (runAbove).
        let run = run_above(top, have, &self.deleted.borrow(), need);
        run.map_err(|err| {
            if !err.is(&err_id_space()) {
                return err;
            }
            let namer = ids.namer.get();
            let by = match named {
                false => vsd::shape_id(page, top, 1),
                true if namer.ok => vsd::shape_id(page, namer.id, namer.dup),
                true => page.to_string(),
            };
            Error::of(ShapeIDsExhausted {
                page: page.to_string(),
                highest: top,
                need,
                by,
                named,
            })
        })
    }
}

#[cfg(test)]
#[path = "shapeids_test.rs"]
mod tests;
