use pptx_model::{Object, Slide};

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
