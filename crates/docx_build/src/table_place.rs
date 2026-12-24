use crate::*;
use docx_edit::w;
use ooxml_tree::Node;

/// MaxGridColumns is the most grid columns a table may have: Word's
/// limit.
pub const MAX_GRID_COLUMNS: i64 = 63;

/// PlaceParagraph builds paragraph para in container before at (at the
/// end when at is nil).
pub type PlaceParagraph<'a> = dyn FnMut(&ooxml_edit::Handle, Node, Option<Node>, &Para) -> std::result::Result<(), gostd::Error>
    + 'a;

/// PlaceTable builds t in container before at (at the end when at is nil)
/// and returns it; para builds each cell paragraph. A cell with no content,
/// or ending in a table, ends with an empty paragraph, as Word requires. A
/// table right after another gets an empty paragraph before it: Word would
/// show the two as one.
pub fn place_table(
    h: &ooxml_edit::Handle,
    container: Node,
    at: impl Into<Option<Node>>,
    t: &Table,
    para: &mut PlaceParagraph,
) -> std::result::Result<Node, gostd::Error> {
    let (grid, cols) = layout(t)?;
    let at = at.into();
    let prev = match at {
        Some(at) => docx_model::prev_element(at),
        None => container
            .last_child()
            .filter(|&n| docx_model::is_element(n))
            .or_else(|| container.last_child().and_then(docx_model::prev_element)),
    };
    if docx_model::meets_table(prev, docx_model::prev_element) {
        para(h, container, at, &empty_para())?;
    }
    // The skeleton is parsed whole, as NewTable's is: rows and cells
    // stand in a table's content model, which is not tabulated for
    // placement one at a time.
    let mut b = String::from("<w:tbl><w:tblPr/><w:tblGrid>");
    let col = format!(
        r#"<w:gridCol w:w="{}"/>"#,
        docx_model::new_twips(container, DEFAULT_COLUMN_WIDTH)
    );
    b += &col.repeat(cols as usize);
    b += "</w:tblGrid>";
    for (row, slots) in t.rows.iter().zip(&grid) {
        b += "<w:tr>";
        if !row.css.is_empty() || row_end(slots) < cols {
            b += "<w:trPr/>";
        }
        for Slot { cell: c, .. } in slots {
            b += if c.colspan > 1 || c.rowspan > 1 || !c.css.is_empty() {
                "<w:tc><w:tcPr/></w:tc>"
            } else {
                "<w:tc/>"
            };
        }
        b += "</w:tr>";
    }
    b += "</w:tbl>";
    let tbl = parse_one(h, container, &b)?;
    h.place_at(container, tbl, at)?;
    let tbl_pr = tbl
        .first_element()
        .ok_or_else(|| gostd::errors::new("build: a new table has no properties"))?;
    table_css(h, tbl_pr, Scope::Table, &t.css)?;
    default_width(h, tbl_pr)?;
    let trs = tbl.elements().into_iter().filter(|tr| tr.local() == "tr");
    for (tr, (row, slots)) in trs.zip(t.rows.iter().zip(&grid)) {
        let mut tcs = Vec::with_capacity(slots.len());
        for c in tr.elements() {
            match c.local() {
                "trPr" => row_properties(h, c, &row.css, cols - row_end(slots))?,
                "tc" => tcs.push(c),
                _ => {}
            }
        }
        for (tc, s) in tcs.into_iter().zip(slots) {
            fill_cell(h, tc, s, para)?;
        }
    }
    Ok(tbl)
}

/// rowEnd is the grid column after a row's last slot.
pub(crate) fn row_end(slots: &[Slot]) -> i64 {
    slots.last().map_or(0, |s| s.col + s.cell.colspan)
}

/// slot is one w:tc of a row: a cell where it starts, or the continuation
/// of a cell spanning down from a row above.
#[derive(Copy, Clone)]
pub(crate) struct Slot<'a> {
    pub(crate) col: i64,
    pub(crate) cell: &'a BuildCell,
    pub(crate) cont: bool,
}

/// layout places the cells on the grid: the slots of each row in column
/// order and the number of grid columns.
pub(crate) fn layout(t: &Table) -> std::result::Result<(Vec<Vec<Slot<'_>>>, i64), gostd::Error> {
    let n = t.rows.len();
    let mut taken: Vec<Vec<bool>> = vec![Vec::new(); n];
    let mut grid: Vec<Vec<Slot>> = vec![Vec::new(); n];
    let mut cols = 0;
    for (ri, row) in t.rows.iter().enumerate() {
        let mut col = 0;
        for c in &row.cells {
            while taken[ri].get(col) == Some(&true) {
                col += 1;
            }
            let end = col.saturating_add(c.colspan.max(0) as usize);
            if end > MAX_GRID_COLUMNS as usize {
                return Err(content_err(format!(
                    "table row {} is wider than {MAX_GRID_COLUMNS} grid columns",
                    ri + 1
                )));
            }
            let covered = taken[ri..]
                .iter_mut()
                .zip(&mut grid[ri..])
                .take(c.rowspan.max(0) as usize);
            for (k, (taken, slots)) in covered.enumerate() {
                if taken.len() < end {
                    taken.resize(end, false);
                }
                taken[col..end].fill(true);
                slots.push(Slot {
                    col: col as i64,
                    cell: c,
                    cont: k > 0,
                });
            }
            col = end;
            cols = cols.max(end as i64);
        }
    }
    for (ri, row) in grid.iter_mut().enumerate() {
        sort_slots(row);
        let mut next = 0;
        for s in row {
            if s.col != next {
                return Err(content_err(format!(
                    "table row {} leaves grid column {} empty before a cell",
                    ri + 1,
                    next + 1
                )));
            }
            next = s.col + s.cell.colspan;
        }
    }
    Ok((grid, cols))
}

/// sortSlots orders a row's slots by column (stable: a row's
/// continuations arrive before its own cells, each group in order).
pub(crate) fn sort_slots(row: &mut [Slot]) {
    row.sort_by_key(|s| s.col);
}

/// fillCell gives tc, a cell of the skeleton, its properties and content.
pub(crate) fn fill_cell(
    h: &ooxml_edit::Handle,
    tc: Node,
    s: &Slot,
    para: &mut PlaceParagraph,
) -> std::result::Result<(), gostd::Error> {
    let c = s.cell;
    if let Some(tc_pr) = tc.first_element() {
        table_css(h, tc_pr, Scope::Cell, &c.css)?;
        if c.colspan > 1 {
            set_val(h, tc_pr, "gridSpan", &c.colspan.to_string())?;
        }
        if s.cont {
            h.ensure_in(tc_pr, &w("vMerge"))?;
        } else if c.rowspan > 1 {
            set_val(h, tc_pr, "vMerge", "restart")?;
        }
    }
    let mut ends_in_table = true;
    if !s.cont {
        for b in &c.blocks {
            if let Some(t) = &b.table {
                ends_in_table = true;
                place_table(h, tc, None, t, para)?;
            } else if let Some(p) = &b.para {
                ends_in_table = false;
                para(h, tc, None, p)?;
            }
        }
    }
    if ends_in_table {
        return para(h, tc, None, &empty_para());
    }
    Ok(())
}

/// empty_para is an empty paragraph without properties.
fn empty_para() -> Para {
    Para {
        attrs: docx_html::ParaAttrs {
            tag: "p".into(),
            ..Default::default()
        },
        atoms: Vec::new(),
    }
}

/// rowProperties writes a row's style and, for a row ending short of the
/// grid, its w:gridAfter into trPr.
pub(crate) fn row_properties(
    h: &ooxml_edit::Handle,
    tr_pr: Node,
    css: &str,
    after: i64,
) -> std::result::Result<(), gostd::Error> {
    if after > 0 {
        let e = ensure_row(h, tr_pr, "gridAfter")?;
        h.set_node_attr(e, &wq(e, "val"), &after.to_string())?;
    }
    table_css(h, tr_pr, Scope::Row, css)
}

/// defaultWidth gives a table with no preferred width written the
/// automatic one, as table.insert does (NewTable: its zero in the form
/// of the part's conformance class).
pub(crate) fn default_width(
    h: &ooxml_edit::Handle,
    tbl_pr: Node,
) -> std::result::Result<(), gostd::Error> {
    if tbl_pr.elements_seq().any(|c| c.local() == "tblW") {
        return Ok(());
    }
    let e = h.ensure_in(tbl_pr, &w("tblW"))?;
    h.set_node_attr(e, &wq(e, "w"), &docx_model::new_twips(e, 0))?;
    h.set_node_attr(e, &wq(e, "type"), "auto")
}

/// setVal ensures bag's child w:local and sets its w:val.
pub(crate) fn set_val(
    h: &ooxml_edit::Handle,
    bag: Node,
    local: &str,
    v: &str,
) -> std::result::Result<(), gostd::Error> {
    let e = h.ensure_in(bag, &w(local.to_string()))?;
    h.set_node_attr(e, &wq(e, "val"), v)
}

/// parseOne parses frag as one detached element for placement under at.
pub(crate) fn parse_one(
    h: &ooxml_edit::Handle,
    at: Node,
    frag: &str,
) -> std::result::Result<Node, gostd::Error> {
    match h.workspace().parse(at, frag.as_bytes(), ns_w())?[..] {
        [n] => Ok(n),
        _ => Err(gostd::errors::new(
            "build: a fragment did not parse as one element",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of rows of cells given as (colspan, rowspan).
    fn table(rows: &[&[(i64, i64)]]) -> Table {
        let cell = |&(colspan, rowspan): &(i64, i64)| BuildCell {
            colspan,
            rowspan,
            ..Default::default()
        };
        let row = |cells: &&[(i64, i64)]| Row {
            cells: cells.iter().map(cell).collect(),
            ..Default::default()
        };
        Table {
            rows: rows.iter().map(row).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn spans_cover_the_rows_below() {
        let t = table(&[&[(2, 1), (1, 2)], &[(1, 1), (1, 9)], &[(1, 1)]]);
        let (grid, cols) = layout(&t).unwrap();
        let got: Vec<Vec<(i64, bool)>> = grid
            .iter()
            .map(|r| r.iter().map(|s| (s.col, s.cont)).collect())
            .collect();
        assert_eq!(cols, 3);
        assert_eq!(
            got,
            [
                vec![(0, false), (2, false)],
                vec![(0, false), (1, false), (2, true)],
                vec![(0, false), (1, true)]
            ]
        );
        assert_eq!(
            grid.iter().map(|r| row_end(r)).collect::<Vec<_>>(),
            [3, 3, 2]
        );
    }

    #[test]
    fn grids_word_cannot_hold() {
        let err = |rows: &[&[(i64, i64)]]| layout(&table(rows)).err().unwrap().to_string();
        assert_eq!(
            err(&[&[(64, 1)]]),
            "table row 1 is wider than 63 grid columns"
        );
        assert_eq!(
            err(&[&[(1, 1), (1, 2)], &[]]),
            "table row 2 leaves grid column 1 empty before a cell"
        );
        assert!(layout(&table(&[&[(63, 1)]])).is_ok());
    }
}
