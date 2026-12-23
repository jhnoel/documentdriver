use gostd::Result;
use pptx_model::{Object, Slide};

/// deletedCellEquations returns the addresses of the equations, as the
/// input pre shows them (slide3/s17/row:2/cell:1/equation:1), of the
/// table cells the plan's row and column deletes removed from table o of
/// pre, in the input's row then cell order. A cell goes exactly when its
/// row or its column does (ops.Tx.DeletedLines); its equations go with
/// it, while those of cells a delete only moved are followed, not listed.
pub(crate) fn deleted_cell_equations(
    tx: &pptx_ops::Tx,
    pre: &Slide,
    o: &Object,
) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let Some(table) = o.table.borrow().clone() else {
        return Ok(out);
    };
    let (rows, cols) = tx.deleted_lines(&format!("{}/{}", pre.name, o.id));
    if rows.is_empty() && cols.is_empty() {
        return Ok(out);
    }
    for (i, row) in (0..).zip(table.cells.iter().flatten()) {
        for (k, c) in (0..).zip(row) {
            if !c.has_text || !(rows.contains_key(&i) || cols.contains_key(&k)) {
                continue;
            }
            let runs = pptx_ops_text::parse(&c.html)?
                .paras
                .into_iter()
                .flat_map(|p| p.runs);
            out.extend(runs.map(|r| r.ref_).filter(|r| !r.is_empty()));
        }
    }
    Ok(out)
}

/// deleted_table_lines returns the addresses of the rows, then the columns
/// the plan deleted from table o of pre, as the input numbers them
/// (slide3/s17/row:2). A line the plan inserted and deleted is not one.
pub(crate) fn deleted_table_lines(tx: &pptx_ops::Tx, pre: &Slide, o: &Object) -> Vec<String> {
    let table = format!("{}/{}", pre.name, o.id);
    let (rows, cols) = tx.deleted_lines(&table);
    let rows = rows.keys().map(|i| format!("{table}/row:{}", i + 1));
    let cols = cols.keys().map(|i| format!("{table}/column:{}", i + 1));
    rows.chain(cols).collect()
}
