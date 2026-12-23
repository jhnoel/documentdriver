use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// cellBegTrigger is the begin trigger cell of a dynamic connector.
pub(crate) const CELL_BEG_TRIGGER: &str = "BegTrigger";

/// cellEndTrigger is the end trigger cell of a dynamic connector.
pub(crate) const CELL_END_TRIGGER: &str = "EndTrigger";

/// walkGluePrefix is the _WALKGLUE formula prefix of a dynamic
/// connector end.
pub(crate) const WALK_GLUE_PREFIX: &str = "_WALKGLUE";

impl Workspace {
    /// DeleteShape deletes the shape at shape: the Shape element with its
    /// children, every Connect row naming a shape whose first occurrence
    /// is deleted (FromSheet or ToSheet, end or control), and the glue
    /// formulas of surviving connectors glued to a deleted shape (the
    /// PAR(PNT(Sheet.N!...)) end formula, the _WALKGLUE end formula and
    /// the _XFTRIGGER trigger formula), keeping each cell's V; a Connects
    /// element this plan created that is left empty goes too
    /// (deleteConnectRows), and so does the page's Shapes when this plan
    /// created it and it is left empty (deleteMadeShapes). It returns
    /// the deleted addresses in document order and the freed survivors'
    /// addresses. A missing shape is an ErrNotFound error.
    pub fn delete_shape(
        &self,
        shape: &str,
    ) -> std::result::Result<(Vec<String>, Vec<String>), gostd::Error> {
        let PageShape {
            a,
            part,
            root,
            idx,
            node: target,
        } = self.page_shape(shape)?;
        let page_addr = vsdx_vsd::page_id(a.container, a.page_dup);
        let mut subtree = std::collections::HashSet::new();
        target.walk(&mut |n| {
            if is_elem(n, vsdx_vsd::ELEM_SHAPE) {
                subtree.insert(n);
            }
            true
        });
        let mut deleted_first = std::collections::BTreeMap::new();
        for (&id, list) in idx.by_id.borrow().iter() {
            if list.first().is_some_and(|n| subtree.contains(n)) {
                deleted_first.insert(id, true);
            }
        }
        let mut deleted = Vec::new();
        target.walk(&mut |n| {
            if !is_elem(n, vsdx_vsd::ELEM_SHAPE) {
                return true;
            }
            if vsdx_vsd::deleted(n) {
                // A deletion marker is not an object: it goes with the
                // shape but is not one of the deleted addresses.
                return false;
            }
            if let Some(id) = shape_id(n) {
                let at = vsdx_vsd::shape_id(&page_addr, id, idx.dup_of(id, n));
                self.note_gone(a.container, n, &at);
                deleted.push(at);
            }
            true
        });
        let mut frees: Vec<FreeEnd> = Vec::new();
        let mut seen_free = std::collections::HashSet::new();
        let mut changed_shapes: Vec<Node> = Vec::new();
        let mut seen_changed = std::collections::HashSet::new();
        let mut removals: Vec<Node> = Vec::new();
        for c in connect_rows(root) {
            let (from_id, from_ok) = connect_id_value(c, "FromSheet");
            let (to_id, to_ok) = connect_id_value(c, "ToSheet");
            let from_deleted = from_ok && deleted_first.contains_key(&from_id);
            let to_deleted = to_ok && deleted_first.contains_key(&to_id);
            if !from_deleted && !to_deleted {
                continue;
            }
            removals.push(c);
            if !to_deleted || from_deleted {
                continue;
            }
            let Some(from_shape) = idx.find(from_id, 1) else {
                continue;
            };
            if seen_changed.insert(from_shape) {
                changed_shapes.push(from_shape);
            }
            let from_cell = c.attr("FromCell").unwrap_or_default();
            if from_cell != vsdx_vsd::FROM_CELL_BEGIN && from_cell != vsdx_vsd::FROM_CELL_END {
                continue;
            }
            let fe = FreeEnd {
                shape: Some(from_shape),
                begin: from_cell == vsdx_vsd::FROM_CELL_BEGIN,
            };
            if seen_free.insert(fe) {
                frees.push(fe);
            }
        }
        self.delete_connect_rows(&part, &removals)?;
        self.free_ends(&part, &page_addr, &frees, &deleted_first)?;
        let rel_ids: Vec<String> = used_rels(target).into_iter().collect();
        let shapes = target.parent();
        self.core.delete(&part, target).map_err(wrap_edit)?;
        self.delete_made_shapes(&part, root, shapes)?;
        self.drop_index(&part);
        self.release_rels(&part, root, &rel_ids)?;
        if a.page_dup == 1 {
            self.drop_id_refs(a.container, Some(&deleted_first))?;
        }
        self.drop_ref_bys(&part, root, &deleted_first)?;
        let changed = changed_shapes
            .into_iter()
            .filter_map(shape_id)
            .map(|id| vsdx_vsd::shape_id(&page_addr, id, 1))
            .collect();
        Ok((deleted, changed))
    }
}

/// freeEnd is one connector end a write frees from its glue: the
/// connector's Shape element and whether the end is its begin.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct FreeEnd {
    pub(crate) shape: Option<Node>,
    pub(crate) begin: bool,
}

impl Workspace {
    /// freeEnds removes the glue formulas of each end in frees, keeping
    /// every cell's V: the end's X and Y formulas when they name a shape of
    /// targets through Sheet.N! (the PAR(PNT(Sheet.N!...)) form) or are
    /// _WALKGLUE, and its trigger formula (BegTrigger, EndTrigger) when it
    /// names one (_XFTRIGGER(Sheet.N!EventXFMod)). Cells the shape does
    /// not store, or stores with no formula, are left alone (object.delete
    /// for the survivors of a deleted shape, object.duplicate for a
    /// copy's ends glued outside it).
    pub(crate) fn free_ends(
        &self,
        part: &str,
        page_addr: &str,
        frees: &[FreeEnd],
        targets: &std::collections::BTreeMap<u32, bool>,
    ) -> std::result::Result<(), gostd::Error> {
        let mut shape_handles: std::collections::HashMap<Node, Rc<ooxml_edit::Handle>> =
            std::collections::HashMap::new();
        for fe in frees {
            let Some(shape) = fe.shape else { continue };
            let h = shape_handles
                .entry(shape)
                .or_insert_with(|| {
                    let label = match shape_id(shape) {
                        Some(id) => vsdx_vsd::shape_id(page_addr, id, 1),
                        None => page_addr.to_string(),
                    };
                    self.core.target(part, &label, &[shape])
                })
                .clone();
            let names = if fe.begin {
                [
                    vsdx_vsd::CELL_BEGIN_X,
                    vsdx_vsd::CELL_BEGIN_Y,
                    CELL_BEG_TRIGGER,
                ]
            } else {
                [vsdx_vsd::CELL_END_X, vsdx_vsd::CELL_END_Y, CELL_END_TRIGGER]
            };
            for name in names {
                let Some(cell) = find_cell(shape, name) else {
                    continue;
                };
                let Some(f) = cell.attr("F") else { continue };
                let mut strip = formula_refs_deleted(&f, targets);
                if name != CELL_BEG_TRIGGER && name != CELL_END_TRIGGER {
                    strip = strip || f.starts_with(WALK_GLUE_PREFIX);
                }
                if strip {
                    h.remove_node_attr(cell, "F").map_err(wrap_edit)?;
                }
            }
        }
        Ok(())
    }
}

/// The Connect rows of a page in document order.
pub(crate) fn connect_rows(root: Node) -> impl Iterator<Item = Node> {
    root.elements_seq()
        .filter(|&cs| is_elem(cs, vsdx_vsd::ELEM_CONNECTS))
        .flat_map(|cs| cs.elements_seq())
        .filter(|&c| is_elem(c, vsdx_vsd::ELEM_CONNECT))
}

/// connect_id with the value Go's parser leaves when it fails (0, or the
/// largest ID for a number that does not fit), which lookups and messages
/// can show.
pub(crate) fn connect_id_value(c: Node, name: &str) -> (u32, bool) {
    let raw = c.attr(name).unwrap_or_default();
    let (u, err) = gostd::strconv::parse_uint_value(&raw, 10, 32);
    (u as u32, err.is_none())
}

/// connectID parses element c's attribute name as a uint32, reporting
/// false when it is absent or does not parse.
pub(crate) fn connect_id(c: Node, name: &str) -> Option<u32> {
    match connect_id_value(c, name) {
        (id, true) => Some(id),
        _ => None,
    }
}

/// formulaRefsDeleted reports whether formula f names a deleted shape
/// through a Sheet.N! reference (the PAR(PNT(Sheet.N!...) and
/// _XFTRIGGER(Sheet.N!...) forms).
pub(crate) fn formula_refs_deleted(
    f: &str,
    deleted: &std::collections::BTreeMap<u32, bool>,
) -> bool {
    let b = f.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let Some(at) = f[i..].find("Sheet.") else {
            return false;
        };
        let pos = i + at;
        let start = pos + 6;
        if pos > 0 && (b[pos - 1] == b'_' || b[pos - 1].is_ascii_alphanumeric()) {
            i = start;
            continue;
        }
        let mut j = start;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j == start {
            i = start;
            continue;
        }
        if let Ok(u) = gostd::strconv::parse_uint(&f[start..j], 10, 32)
            && deleted.contains_key(&(u as u32))
        {
            return true;
        }
        i = j;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_refs() {
        let deleted = std::collections::BTreeMap::from([(7, true)]);
        for (f, want) in [
            (
                "PAR(PNT(Sheet.7!Connections.X1,Sheet.7!Connections.Y1))",
                true,
            ),
            ("_XFTRIGGER(Sheet.7!EventXFMod)", true),
            ("Sheet.70!PinX+Sheet.7", true),
            ("Sheet.70!PinX", false),
            ("MySheet.7!PinX", false),
            ("_Sheet.7!PinX", false),
            ("éSheet.7!PinX", true),
            ("Sheet.é!PinX", false),
            ("Sheet.99999999999!PinX", false),
            ("", false),
        ] {
            assert_eq!(formula_refs_deleted(f, &deleted), want, "{f}");
        }
    }
}
