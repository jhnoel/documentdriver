use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// InsertTable is table.insert (docxdriver's insert_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct InsertTable {
    #[tag(
        json = "at",
        doc = "The paragraph to insert beside: its id as read shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name."
    )]
    pub at: ParagraphAddress,
    #[tag(json = "position", doc = "Before or after at.")]
    pub position: InsertPosition,
    #[tag(
        json = "cells",
        default_ = "null",
        chars = "xml",
        doc = "The rows of the table, each a list of its cells' content: inline HTML. The table has as many rows as the list and as many columns as its longest row; the cells a shorter row leaves out are empty."
    )]
    pub cells: Option<Vec<Vec<String>>>,
    #[tag(
        json = "rows",
        default_ = "null",
        doc = "The number of rows of an empty table, 1 to 100. Leave it out with cells."
    )]
    pub rows: Option<Whole>,
    #[tag(
        json = "columns",
        default_ = "null",
        doc = "The number of columns of an empty table, 1 to 100. Leave it out with cells."
    )]
    pub columns: Option<Whole>,
    #[tag(
        json = "column_widths",
        default_ = "null",
        doc = "One width for each column, above 0, at most 1584."
    )]
    pub column_widths: Option<Vec<Points>>,
    #[tag(
        json = "header",
        default_ = "null",
        doc = "Whether the first row is a header row, which repeats at the top of each page the table runs on to (row.format repeating_header)."
    )]
    pub header: Option<bool>,
    #[tag(
        json = "as",
        default_ = "null",
        doc = "A name for what is new; later operations write $name for the table and $name/row:1/cell:1 for a cell or its paragraph."
    )]
    pub alias: Option<String>,
}

impl Spec for InsertTable {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opTableInsert is table.insert's entry in the operation table.
pub(crate) fn op_table_insert() -> OpDef {
    OpDef {
        name: "table.insert".into(),
        new: Some(Rc::new(|| Box::new(InsertTable::default()))),
        rules: insert_table_rules(),
        track_guards: vec!["inserting after the last block of a table cell".into()],
        ..Default::default()
    }
}

/// onlyMarkers reports whether no block follows in the cell from ref, its
/// next element, on: only markers (bookmark ends, range ends) or nothing.
fn only_markers(ref_: Option<Node>) -> bool {
    std::iter::successors(ref_, |&n| docx_model::next_element(n)).all(|n| {
        docx_model::BODY_MILESTONES
            .iter()
            .any(|l| docx_model::is_w(n, l))
    })
}

impl InsertTable {
    /// size is the number of rows and columns: those of cells, else those
    /// given; 0 for one that neither says.
    pub(crate) fn size(&self) -> (i64, i64) {
        let given = |n: Option<Whole>| n.map_or(0, Whole::int);
        match &self.cells {
            Some(cells) => (
                cells.len() as i64,
                cells.iter().map(Vec::len).max().unwrap_or(0) as i64,
            ),
            None => (given(self.rows), given(self.columns)),
        }
    }

    /// Run inserts a table (its size from cells, or rows and columns) before or after a paragraph of the
    /// body or of a table cell (table_structure.rs insert), its cells filled
    /// row by row with the inline content of cells (the build lowering,
    /// build.NewTable and build.Inline). Every cell paragraph gets its id at
    /// once, so later operations address it; with `as`, "$as" names the table
    /// and "$as/row:N/cell:M" its cells. Tracked, every row is a row insertion and every cell's
    /// content an insertion, as Word writes an inserted table. A table that
    /// would end a cell needs a paragraph after it: direct mode adds one;
    /// track mode refuses, since rejecting could not take it away. Beside
    /// another table an empty paragraph goes between the two, which Word
    /// would show as one; tracked, it is inserted with the table. A
    /// section-break paragraph is refused as the anchor.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (part, _) = env.main()?;
        let (p, id) = env.body_paragraph(&self.at, "table.insert")?;
        if docx_model::child_w(p, "pPr")
            .is_some_and(|ppr| docx_model::child_w(ppr, "sectPr").is_some())
        {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "paragraph {id} ends a section: a table cannot be inserted at a section-boundary paragraph"
                ),
            ));
        }
        let c = match p.parent() {
            Some(c) if docx_model::is_w(c, "body") || docx_model::is_w(c, "tc") => c,
            _ => {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!("paragraph {id} is not a paragraph of the body or of a table cell"),
                ));
            }
        };
        let (rows, cols) = self.size();
        let mut contents = vec![ParagraphHTML::default(); (rows * cols) as usize];
        for (r, row) in self.cells.iter().flatten().enumerate() {
            for (k, s) in row.iter().enumerate() {
                contents[r * cols as usize + k] = cell_html(s, &cell_field(r as i64, k as i64))?;
            }
        }
        let ws = env.work();
        let reg = ws.registry();
        let before = self.position.0 == "before";
        let ref_ = if before {
            Some(p)
        } else {
            docx_model::next_element(reg.insert_after(p))
        };
        let ends_cell = docx_model::is_w(c, "tc") && only_markers(ref_);
        if ends_cell && env.mode.0 == MODE_TRACK {
            return Err(reject(
                "refused_in_mode",
                "",
                "table.insert cannot be tracked as the last block of a table cell: the cell needs a new paragraph after it, which rejecting cannot take away; insert before the paragraph or use a change_mode direct plan",
            ));
        }
        let core = ws.core();
        let label = format!("table.insert at {id}");
        let anchor = core.range(&part, &label, p, p)?;
        let widths: Vec<i64> = self.column_widths.iter().flatten().map(|w| w.0).collect();
        let header = self.header == Some(true);
        let (tbl, paras) = docx_build::new_table(&anchor, c, rows, cols, &widths, header)?;
        anchor
            .place_at(c, tbl, ref_)
            .map_err(|err| misplaced(err, &id, c))?;
        if !before {
            reg.note_inserted_after(p, tbl);
        }
        let h = core.range(&part, &label, tbl, tbl)?;
        if ends_cell {
            append_paragraph(env, &anchor, c)?;
        }
        let mut paras = paras;
        let cells = paras.len();
        let beside = [
            (
                docx_model::meets_table(docx_model::prev_element(tbl), docx_model::prev_element),
                Some(tbl),
            ),
            (
                docx_model::meets_table(docx_model::next_element(tbl), docx_model::next_element),
                docx_model::next_element(tbl),
            ),
        ];
        for (_, at) in beside.into_iter().filter(|&(meets, _)| meets) {
            let gap = empty_paragraph(env, c)?;
            anchor.place_at(c, gap, at)?;
            paras.push(gap);
        }
        env.cell_ids(&anchor, &part, &paras)?;
        let gaps = paras.split_off(cells);
        let opt = env.cell_options();
        let mut groups: Vec<Vec<Node>> = Vec::new();
        for (i, (&cp, ct)) in (0..).zip(paras.iter().zip(&contents)) {
            groups.extend(fill_cell(
                &h,
                cp,
                ct,
                &opt,
                &cell_field(i / cols, i % cols),
            )?);
        }
        if env.mode.0 == MODE_TRACK {
            for tr in table_rows(tbl) {
                env.reviser().mark_row(&h, tr, "ins")?;
            }
            for g in &groups {
                env.reviser().insert(&h, g)?;
            }
            for &gap in &gaps {
                env.reviser().mark_paragraph(&anchor, gap, "ins")?;
            }
        }
        env.refresh_tables()?;
        if let Some(alias) = &self.alias
            && let Err(err) = reg.bind_table(alias, tbl)
        {
            return Err(reject("invalid_operation", "as", err.to_string()));
        }
        Ok(())
    }
}

/// cellField is the plan path of one cell's html.
pub(crate) fn cell_field(r: i64, c: i64) -> String {
    format!("cells[{r}][{c}]")
}
