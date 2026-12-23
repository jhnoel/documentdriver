use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

impl Reader<'_> {
    /// table reads a table frame's grid through derive.ReadTable, the read
    /// half the cell writes share: column widths, row heights and each cell's
    /// text body in the text grammar (the reader shapes use), with its spans
    /// and merge flags. A part that cannot be read is left out with a note;
    /// a table without an a:tbl shows no grid at all.
    pub(crate) fn table(&self, o: &Object, frame: Node) {
        let Some(tbl) = pptx_derive::table_elem(frame).flatten() else {
            o.omit("cells", "table frame has no a:tbl");
            return;
        };
        let g = pptx_derive::read_table(tbl);
        let mut t = Table::default();
        match &g.cols_err {
            Some(err) => o.omit("cols", err.to_string()),
            None => t.cols = Some(emus(&g.cols)),
        }
        match &g.rows_err {
            Some(err) => o.omit("rows", err.to_string()),
            None => t.rows = Some(emus(&g.rows)),
        }
        match &g.cells_err {
            Some(err) => o.omit("cells", err.to_string()),
            None => {
                let mut cells = Vec::with_capacity(g.cells.len());
                for (i, row) in g.cells.iter().enumerate() {
                    let at = format!("{}/{}/row:{}", self.s.name, o.id, i + 1);
                    cells.push(
                        row.iter()
                            .enumerate()
                            .map(|(k, c)| self.cell(o, c, &format!("{at}/cell:{}", k + 1)))
                            .collect(),
                    );
                }
                t.cells = Some(cells);
            }
        }
        *o.table.borrow_mut() = Some(Rc::new(t));
    }

    /// cell reads one table cell, whose address is at.
    fn cell(&self, o: &Object, c: &pptx_derive::TableCell, at: &str) -> ModelCell {
        if c.merged() {
            return ModelCell {
                merged: true,
                ..Default::default()
            };
        }
        ModelCell {
            merged: false,
            html: c
                .body
                .map(|body| self.html(o, body, at).0)
                .unwrap_or_default(),
            has_text: c.body.is_some(),
            col_span: c.grid_span,
            row_span: c.row_span,
        }
    }
}

/// emus converts stored EMU values to the model's floats.
pub(crate) fn emus(v: &[pptx_derive::EMU]) -> Vec<f64> {
    v.iter().map(|x| x.0 as f64).collect()
}
