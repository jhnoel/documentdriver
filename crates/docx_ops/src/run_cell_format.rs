use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;
use std::sync::LazyLock;

/// FormatCell is cell.format (docxdriver's format_cell).
#[derive(Clone, Default, godrive::Plan)]
pub struct FormatCell {
    #[tag(
        json = "at",
        doc = "The cell, table:1/row:2/cell:1 as read shows it, or $name/row:2/cell:1."
    )]
    pub at: String,
    #[tag(
        json = "width",
        default_ = "null",
        doc = "Points, 0 to 1584; a percentage above 0, at most 100, as \"50%\"; or \"auto\", which lets Word choose."
    )]
    pub width: Option<TableWidth>,
    #[tag(
        json = "borders",
        default_ = "null",
        doc = "The sides given are set, the others stay."
    )]
    pub borders: Option<TableBorders>,
    #[tag(json = "fill", default_ = "null", doc = "#RRGGBB.")]
    pub fill: Option<String>,
    #[tag(
        json = "padding",
        default_ = "null",
        doc = "The space inside the cell; the sides given are set."
    )]
    pub padding: Option<CellPadding>,
    #[tag(
        json = "vertical_alignment",
        default_ = "null",
        enum_ = "top,center,bottom",
        schema = "w:ST_VerticalJc",
        doc = "Where the content stands in the cell."
    )]
    pub vertical_alignment: Option<String>,
    #[tag(
        json = "clear",
        default_ = "[]",
        enum_ = "width,borders,fill,padding,vertical_alignment",
        doc = "Properties to remove, so that the cell has its table's."
    )]
    pub clear: Vec<String>,
}

impl Spec for FormatCell {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opCellFormat is cell.format's entry in the operation table.
pub(crate) fn op_cell_format() -> OpDef {
    OpDef {
        name: "cell.format".into(),
        new: Some(Rc::new(|| Box::new(FormatCell::default()))),
        rules: format_cell_rules(),
        normalize: Some(Rc::new(normalize_format_cell)),
        ..Default::default()
    }
}

/// cellClears are the cell properties clear removes, by field.
pub(crate) static CELL_CLEARS: LazyLock<std::collections::BTreeMap<String, String>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("borders".into(), "tcBorders".into()),
            ("fill".into(), "shd".into()),
            ("padding".into(), "tcMar".into()),
            ("vertical_alignment".into(), "vAlign".into()),
            ("width".into(), "tcW".into()),
        ])
    });

impl FormatCell {
    /// sets reports whether the format sets any cell property.
    pub(crate) fn sets(&self) -> bool {
        self.width.is_some()
            || self.borders.is_some()
            || self.fill.is_some()
            || self.padding.is_some()
            || self.vertical_alignment.is_some()
    }
}

impl Env {
    /// logicalCell resolves a cell address to the cells that make up the
    /// logical cell: the cell itself, or a vertical merge's restart and its
    /// continuations. A continuation or a legacy w:hMerge cell is refused: the
    /// logical cell is addressed by its restart, and hMerge is not modelled.
    pub(crate) fn logical_cell(
        &self,
        at: &str,
    ) -> std::result::Result<(TableTarget, Vec<Node>), gostd::Error> {
        let t = self.resolve_table(at)?;
        let Some(cell) = t.cell else {
            return Err(reject(
                "not_found",
                "at",
                format!("{at} does not name a cell"),
            ));
        };
        let g = read_grid(t.table.expect("a resolved address names a table"));
        let ri = t.row.map_or(-1, |row| g.row_index(row));
        let ci = if ri >= 0 {
            g.rows[ri as usize].index(cell)
        } else {
            -1
        };
        if ci < 0 {
            return Err(reject(
                "unreadable_target",
                "at",
                format!("{at} is not a cell of a table row"),
            ));
        }
        let c = &g.rows[ri as usize].cells[ci as usize];
        if c.merge == Vmerge::Continue {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "{at} is a vertical-merge continuation; address the merged cell by its first cell"
                ),
            ));
        }
        if c.hmerge {
            return Err(reject(
                "operation_failed",
                "at",
                format!("{at} uses a legacy horizontal merge (w:hMerge); it cannot be edited"),
            ));
        }
        let Some((cells, _)) = g.vertical_run(ri, ci) else {
            return Err(reject(
                "unreadable_target",
                "at",
                format!("{at} is a vertical merge whose continuations span other grid columns"),
            ));
        };
        Ok((t, cells))
    }
}

/// shownRun returns the cells of the logical cell target t names as read
/// shows its table: the rows and cells inside content controls and custom
/// XML, which no address counts, are laid on the grid too. It is nil when
/// the merge cannot be followed.
fn shown_run(t: &TableTarget) -> Option<Vec<Node>> {
    let (tbl, tc) = (t.table?, t.cell?);
    let rows: Vec<GridRow> = docx_view::table_rows(tbl)
        .into_iter()
        .map(|tr| lay_cells(tr, docx_view::row_cells(tr)))
        .collect();
    let at = |r: &GridRow| r.cells.iter().position(|c| c.tc == tc);
    let (ri, ci) = rows
        .iter()
        .enumerate()
        .find_map(|(ri, r)| Some((ri as i64, at(r)? as i64)))?;
    let g = TableGrid {
        tbl,
        grid: None,
        cols: Vec::new(),
        rows,
    };
    g.vertical_run(ri, ci).map(|(cells, _)| cells)
}

impl FormatCell {
    /// Run formats a logical cell (tables.rs format_cell): its width, borders,
    /// margins, fill and vertical alignment, on every physical cell of a
    /// vertical merge, each recorded as a w:tcPrChange; direct mode accepts
    /// them. A cell with a pending property change is refused.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (t, cells) = env.logical_cell(&self.at)?;
        if !shown_run(&t).is_some_and(|shown| shown == cells) {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "{} is a vertical merge that a content control or custom XML in the table divides; it cannot be formatted as one cell",
                    self.at
                ),
            ));
        }
        for &c in &cells {
            if pending_record(docx_model::child_w(c, "tcPr"), "tcPrChange") {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "{} has a pending property change (w:tcPrChange); accept or reject it first",
                        self.at
                    ),
                ));
            }
        }
        let f = &*self;
        let (main, _) = env.main()?;
        let h = env.work().core().target(&main, &self.at, &cells);
        for &c in &cells {
            if docx_model::child_w(c, "tcPr").is_none() && !f.sets() {
                continue;
            }
            let (tc_pr, created) = ensure_bag(&h, c, "tcPr")?;
            let w = PropWriter {
                h: h.clone(),
                bag: Some(tc_pr),
            };
            env.reviser().property(&h, tc_pr, &mut || f.apply(&w))?;
            drop_if_empty(&h, tc_pr, created)?;
        }
        Ok(())
    }
}

impl FormatCell {
    /// apply writes the cell format into one w:tcPr.
    pub(crate) fn apply(&self, w: &PropWriter) -> std::result::Result<(), gostd::Error> {
        if let Some(width) = &self.width {
            w.width(w.bag, "tcW", width, "width")?;
        }
        if let Some(borders) = &self.borders {
            w.borders("tcBorders", borders)?;
        }
        if let Some(padding) = &self.padding {
            w.padding("tcMar", padding)?;
        }
        if let Some(fill) = &self.fill {
            let n = w.ensure(w.bag, "shd")?;
            if docx_model::attr(n, "val").is_none() {
                w.set(n, "val", "clear")?;
            }
            w.set(n, "fill", fill.strip_prefix('#').unwrap_or(fill))?;
            for a in ["themeFill", "themeFillTint", "themeFillShade"] {
                w.unset(n, a)?;
            }
        }
        if let Some(v) = &self.vertical_alignment {
            w.val("vAlign", v)?;
        }
        w.clears(&self.clear, &CELL_CLEARS)
    }
}
