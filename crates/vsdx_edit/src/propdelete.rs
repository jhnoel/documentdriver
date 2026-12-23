use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::Node;
use ooxml_xmlscan::escape_attr;
use std::collections::BTreeMap;
use vsdx_vsd as vsd;

impl Workspace {
    /// DeleteProp deletes the effective shape data row row of the shape at
    /// shape: a row the master does not define is removed, a row the master
    /// defines is replaced locally by a Del row (the local cells go) so the
    /// shape stops inheriting it. A row that is already gone is an
    /// ErrNotFound error, as is a missing shape. A Property section this
    /// plan created that the removal leaves empty goes too (madeEmpty).
    pub fn delete_prop(&self, shape: &str, row: &str) -> Result<()> {
        if row.is_empty() {
            return Err(errorf!("vsdx edit: a prop has no name"));
        }
        let (part, shape_node) = self.shape_for_prop(shape)?;
        let master_defines = self.master_defines_row(shape_node, row);
        let section = find_child(shape_node, vsd::ELEM_SECTION, vsd::SECTION_PROPERTY);
        let local = section.and_then(|s| find_child(s, vsd::ELEM_ROW, row));
        let gone = |n: Option<Node>| n.is_some_and(|n| n.attr("Del").as_deref() == Some("1"));
        if gone(section) || gone(local) {
            return Err(not_found_at(&vsd::prop_id(shape, row)));
        }
        let h = self.core.target(&part, shape, &[shape_node]);
        if !master_defines {
            let Some(local) = local else {
                return Err(not_found_at(&vsd::prop_id(shape, row)));
            };
            h.remove_node(local).map_err(wrap_edit)?;
            if self.made_empty(section) {
                h.remove_node(section).map_err(wrap_edit)?;
            }
            return Ok(());
        }
        if let (Some(section), Some(local)) = (section, local) {
            let n = self.parse_del_row(section, row)?;
            return h.replace_with(local, n).map_err(wrap_edit);
        }
        let section = self.ensure_property_section(&part, shape_node)?;
        let n = self.parse_del_row(section, row)?;
        let pos = self
            .core
            .slot_end(
                section,
                "v:Section",
                &vsdx_ns().name(vsd::ELEM_ROW),
                true,
                None,
                None,
            )
            .map_err(wrap_edit)?;
        self.core.insert(&part, pos, n, &[]).map_err(wrap_edit)
    }

    /// parse_del_row parses the deletion Row of row under section.
    fn parse_del_row(&self, section: Node, row: &str) -> Result<Node> {
        let nodes = self
            .core
            .parse(section, prop_del_fragment(row).as_bytes(), &BTreeMap::new())
            .map_err(|err| errorf!(wrap err; "vsdx edit: Del row {row}: {err}"))?;
        single_elem(&nodes, vsd::ELEM_ROW)
            .ok_or_else(|| errorf!("vsdx edit: Del row fragment is not a single Row element"))
    }

    /// masterDefinesRow reports whether the master shape of the shape
    /// shapeNode defines the Property row row, as PropState resolves it: the
    /// master shape's own row, not one it deletes.
    pub(crate) fn master_defines_row(
        &self,
        shape_node: impl Into<Option<Node>>,
        row: &str,
    ) -> bool {
        let is = prop_shape(shape_node);
        let Some(ms) = vsdx_inherit::new(&self.doc).master_shape(Some(&is)) else {
            return false;
        };
        let Some(sheet) = ms.sheet.borrow().clone() else {
            return false;
        };
        sheet
            .rows(vsd::SECTION_PROPERTY)
            .iter()
            .find(|key| key.row == row)
            .is_some_and(|key| !sheet.deleted(key))
    }
}

/// propDelFragment returns the deletion Row of row as XML: a Row named
/// row with Del="1" and no cells, as Visio writes a hidden master row.
pub(crate) fn prop_del_fragment(row: &str) -> String {
    format!("<Row N='{}' Del='1'/>", escape_attr(row, b'\''))
}
