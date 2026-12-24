use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;

/// MovedEnd is one connector end a move left off its glue: the
/// connector's address (its first shape with its stored ID), its
/// stored ID, and whether it is the begin (BeginX) or the end (EndX).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MovedEnd {
    pub connector: String,
    pub id: u32,
    pub begin: bool,
}

impl MovedEnd {
    /// String returns the end as the stale detail names it:
    /// "<connector address> begin" or "<connector address> end".
    pub fn string(&self) -> String {
        format!(
            "{} {}",
            self.connector,
            if self.begin { "begin" } else { "end" }
        )
    }
}

/// Of each page whose layer list the plan gave, its layers by the name they
/// have now, with the name the input has the layer under, none for a new one.
pub type LayerNames = BTreeMap<String, BTreeMap<String, Option<String>>>;

impl Workspace {
    /// relist_layers records that the layers of page are now those of names,
    /// each with the name it had before, none for a new one.
    pub fn relist_layers(&self, page: &str, names: &[(String, Option<String>)]) {
        let mut all = self.layer_names.borrow_mut();
        let old = all.remove(page).unwrap_or_default();
        let input = |was: &String| old.get(was).cloned().unwrap_or_else(|| Some(was.clone()));
        let now = names
            .iter()
            .map(|(name, was)| (name.clone(), was.as_ref().and_then(input)))
            .collect();
        all.insert(page.to_string(), now);
    }

    /// layer_names is what relist_layers recorded.
    pub fn layer_names(&self) -> LayerNames {
        self.layer_names.borrow().clone()
    }

    /// leave_end records that end was left where it was though what it is
    /// glued to moved, and why, as the reason of a stale_connector hazard.
    pub fn leave_end(&self, end: MovedEnd, reason: &'static str) {
        self.left.borrow_mut().insert(end, reason);
    }

    /// left_ends are the ends leave_end recorded, each with its last reason.
    pub fn left_ends(&self) -> std::collections::BTreeMap<MovedEnd, &'static str> {
        self.left.borrow().clone()
    }

    /// MoveShape writes cells to the shape at shape (as SetCells does) and
    /// returns the connector ends that the move leaves stale, in Connect
    /// document order: a BeginX or EndX Connect whose connector and whose
    /// glue target move differently, that is, exactly one of them is the
    /// shape or inside it. A connector and its target inside one moved
    /// group keep their relative geometry and are not stale. An empty
    /// cells writes nothing, returns no stale ends, and declares nothing.
    /// A missing shape is an ErrNotFound error.
    pub fn move_shape(
        &self,
        shape: &str,
        cells: &[EditCell],
    ) -> std::result::Result<Vec<MovedEnd>, gostd::Error> {
        if cells.is_empty() {
            return Ok(Vec::new());
        }
        let PageShape {
            a,
            root,
            idx,
            node: target,
            ..
        } = self.page_shape(shape)?;
        let stale = move_stale_ends(
            root,
            &idx,
            target,
            &vsdx_vsd::page_id(a.container, a.page_dup),
        );
        self.set_cells(shape, cells)?;
        Ok(stale)
    }
}

/// moveStaleEnds returns the ends a move of target leaves stale: for
/// each Connect of the page with a BeginX or EndX FromCell, the end
/// when exactly one of the connector and the glue target is target or
/// inside it. Shape lookup is the cached
/// shape index and ancestry is the parent chain, so no walk of the
/// moved subtree is made.
pub(crate) fn move_stale_ends(
    root: Node,
    idx: &ShapeIndex,
    target: Node,
    page_addr: &str,
) -> Vec<MovedEnd> {
    let mut stale = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for c in connect_rows(root) {
        let from_cell = c.attr("FromCell").unwrap_or_default();
        let begin = from_cell == vsdx_vsd::FROM_CELL_BEGIN;
        if !begin && from_cell != vsdx_vsd::FROM_CELL_END {
            continue;
        }
        let Some(from_id) = connect_id(c, "FromSheet") else {
            continue;
        };
        let from_moved = move_inside(idx.find(from_id, 1), target);
        let to_moved =
            connect_id(c, "ToSheet").is_some_and(|to_id| move_inside(idx.find(to_id, 1), target));
        if from_moved == to_moved || !seen.insert(MoveEnd { id: from_id, begin }) {
            continue;
        }
        stale.push(MovedEnd {
            connector: move_addr(page_addr, from_id),
            id: from_id,
            begin,
        });
    }
    stale
}

/// moveEnd is one end of one connector, for deduplication.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct MoveEnd {
    pub(crate) id: u32,
    pub(crate) begin: bool,
}

/// moveInside reports whether node is target or inside it, by walking
/// the parent chain, bounded at 512 steps (the tokenizer's depth cap).
pub(crate) fn move_inside(node: impl Into<Option<Node>>, target: Node) -> bool {
    let mut node = node.into();
    for _ in 0..=512 {
        match node {
            Some(n) if n == target => return true,
            Some(n) => node = n.parent(),
            None => return false,
        }
    }
    false
}

/// moveAddr returns the address of the first shape with stored ID id
/// ("page0/s3"), the shape moveStaleEnds looked up.
pub(crate) fn move_addr(page_addr: &str, id: u32) -> String {
    vsdx_vsd::shape_id(page_addr, id, 1)
}
