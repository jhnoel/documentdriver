use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::Node;
use ooxml_xmlscan::escape_attr;
use std::collections::BTreeMap;
use vsdx_vsd as vsd;

impl Workspace {
    /// SetRowCells sets cells (name, V, U, F; an empty U or F removes the
    /// attribute) in the named row row of section on the shape at shape
    /// (Controls.TextPosition is section "Control", row "TextPosition"):
    /// the shape's own row when it stores one (and has not deleted it),
    /// else a new local row holding only these cells, in a section created
    /// in schema order when the shape has none, as Visio writes an
    /// instance's override of its master's row. A missing shape is an
    /// ErrNotFound error.
    pub fn set_row_cells(
        &self,
        shape: &str,
        section: &str,
        row: &str,
        cells: &[EditCell],
    ) -> Result<()> {
        if section.is_empty() || row.is_empty() {
            return Err(errorf!("vsdx edit: a row needs a section and a name"));
        }
        if cells.iter().any(|c| c.n.is_empty()) {
            return Err(errorf!("vsdx edit: a cell has no name"));
        }
        let (part, shape_node) = self.shape_for_prop(shape)?;
        self.note_written(&part, shape_node);
        let local = find_child(shape_node, vsd::ELEM_SECTION, section)
            .and_then(|sec| find_child(sec, vsd::ELEM_ROW, row));
        if let Some(local) = local.filter(|l| l.attr("Del").as_deref() != Some("1")) {
            let h = self.cell_target(&part, shape, shape_node);
            for c in cells {
                self.set_row_cell(&part, &h, local, c)?;
            }
            return Ok(());
        }
        let sec = self.ensure_section(&part, shape_node, section)?;
        let mut b = format!("<Row N='{}'>", escape_attr(row, b'\''));
        for c in cells {
            b.push_str(&cell_fragment(c));
        }
        b.push_str("</Row>");
        let nodes = self
            .core
            .parse(sec, b.as_bytes(), &BTreeMap::new())
            .map_err(|err| errorf!(wrap err; "vsdx edit: row {row}: {err}"))?;
        let Some(n) = single_elem(&nodes, vsd::ELEM_ROW) else {
            return Err(errorf!(
                "vsdx edit: row fragment is not a single Row element"
            ));
        };
        let pos = self
            .core
            .slot_end(
                sec,
                "v:Section",
                &vsdx_ns().name(vsd::ELEM_ROW),
                true,
                None,
                None,
            )
            .map_err(wrap_edit)?;
        self.core.insert(&part, pos, n, &[]).map_err(wrap_edit)
    }

    /// setRowCell sets cell c in the stored row: the existing Cell's V, U
    /// and F, or a new Cell at the end of the row's Cell slot.
    pub(crate) fn set_row_cell(
        &self,
        part: &str,
        h: &ooxml_edit::Handle,
        row: Node,
        c: &EditCell,
    ) -> Result<()> {
        if let Some(existing) = find_cell(row, &c.n) {
            h.set_node_attr(existing, "V", &c.v).map_err(wrap_edit)?;
            set_or_remove(h, existing, "U", &c.u).map_err(wrap_edit)?;
            return set_or_remove(h, existing, "F", &c.f);
        }
        let not_one =
            |err: &str| errorf!("vsdx edit: cell {}: not a single Cell element ({err})", c.n);
        let nodes = self
            .core
            .parse(row, cell_fragment(c).as_bytes(), &BTreeMap::new())
            .map_err(|err| not_one(&err.to_string()))?;
        let Some(n) = single_elem(&nodes, vsd::ELEM_CELL) else {
            return Err(not_one("<nil>"));
        };
        let at = self
            .core
            .slot_end(
                row,
                "v:Row",
                &vsdx_ns().name(vsd::ELEM_CELL),
                true,
                None,
                None,
            )
            .map_err(wrap_edit)?;
        self.core.insert(part, at, n, &[])
    }
}

/// cell_fragment returns the Cell element of c as XML: N, V, and U and F
/// when they are not empty.
fn cell_fragment(c: &EditCell) -> String {
    let mut b = format!(
        "<Cell N='{}' V='{}'",
        escape_attr(&c.n, b'\''),
        escape_attr(&c.v, b'\'')
    );
    for (name, value) in [("U", &c.u), ("F", &c.f)] {
        if !value.is_empty() {
            b.push_str(&format!(" {name}='{}'", escape_attr(value, b'\'')));
        }
    }
    b.push_str("/>");
    b
}
