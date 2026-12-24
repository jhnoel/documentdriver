use crate::*;
use docx_model::{child_w, is_w, new_twips};
use ooxml_tree::Node;

/// DefaultColumnWidth is the width of a new table's grid columns, in
/// twips (docxdriver's 2400, 1.67 inches), written in the form of the
/// part's conformance class (model.NewTwips: 120pt in a Strict part).
pub const DEFAULT_COLUMN_WIDTH: i64 = 2400;

/// MaxTableSize bounds a new table's rows and columns (the plan rule).
pub const MAX_TABLE_SIZE: i64 = 100;

gostd::sentinel! {
    /// ErrTableSize is a table shape outside 1..MaxTableSize.
    pub fn err_table_size = "build: a new table has 1 to 100 rows and columns"
}

/// NewTable returns a detached new table of rows x columns empty cells,
/// parsed for placement under element at (a body or a cell), and its cell
/// paragraphs in row-major order. widths are the columns' widths in
/// twentieths of a point, empty for the default width; header makes the
/// first row repeat on each page. The caller places the table
/// (Handle.PlaceAt) and fills the paragraphs.
pub fn new_table(
    h: &ooxml_edit::Handle,
    at: Node,
    rows: i64,
    columns: i64,
    widths: &[i64],
    header: bool,
) -> std::result::Result<(Node, Vec<Node>), gostd::Error> {
    let size = 1..=MAX_TABLE_SIZE;
    if !size.contains(&rows) || !size.contains(&columns) {
        return Err(err_table_size());
    }
    let (rows, columns) = (rows as usize, columns as usize);
    let grid: String = (0..columns)
        .map(|i| {
            let w = widths.get(i).copied().unwrap_or(DEFAULT_COLUMN_WIDTH);
            format!(r#"<w:gridCol w:w="{}"/>"#, new_twips(at, w))
        })
        .collect();
    let row = |props: &str| {
        format!(
            "<w:tr>{props}{}</w:tr>",
            "<w:tc><w:p/></w:tc>".repeat(columns)
        )
    };
    let first = if header {
        "<w:trPr><w:tblHeader/></w:trPr>"
    } else {
        ""
    };
    let frag = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="auto"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{}{}</w:tbl>"#,
        new_twips(at, 0),
        row(first),
        row("").repeat(rows - 1)
    );
    let nodes = h.workspace().parse(at, frag.as_bytes(), ns_w())?;
    let [t] = nodes[..] else {
        return Err(gostd::errors::new(
            "build: a new table did not parse as one element",
        ));
    };
    let mut paras = Vec::with_capacity(rows * columns);
    for tr in t.elements_seq().filter(|&tr| is_w(tr, "tr")) {
        paras.extend(tr.elements_seq().filter_map(|tc| child_w(tc, "p")));
    }
    Ok((t, paras))
}
