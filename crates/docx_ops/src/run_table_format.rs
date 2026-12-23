use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;
use std::sync::LazyLock;

/// FormatTable is table.format (docxdriver's format_table).
#[derive(Clone, Default, godrive::Plan)]
pub struct FormatTable {
    #[tag(json = "at", doc = "The table, table:1 as read shows it, or $name.")]
    pub at: String,
    #[tag(
        json = "width",
        default_ = "null",
        doc = "Points, 0 to 1584; a percentage above 0, at most 100, as \"50%\"; or \"auto\", which lets Word choose."
    )]
    pub width: Option<TableWidth>,
    #[tag(
        json = "column_widths",
        default_ = "null",
        doc = "One width for each column of the grid, above 0, at most 1584."
    )]
    pub column_widths: Option<Vec<Points>>,
    #[tag(
        json = "layout",
        default_ = "null",
        enum_ = "autofit,fixed",
        schema = "w:ST_TblLayoutType",
        doc = "fixed keeps the column widths; autofit lets Word fit them to the content."
    )]
    pub layout: Option<String>,
    #[tag(
        json = "alignment",
        default_ = "null",
        enum_ = "left,center,right",
        schema = "w:ST_JcTable",
        doc = "Where the table stands between the margins."
    )]
    pub alignment: Option<String>,
    #[tag(
        json = "borders",
        default_ = "null",
        doc = "The sides given are set, the others stay."
    )]
    pub borders: Option<TableBorders>,
    #[tag(
        json = "cell_spacing",
        default_ = "null",
        doc = "The space between cells, 0 to 1584."
    )]
    pub cell_spacing: Option<Points>,
    #[tag(
        json = "padding",
        default_ = "null",
        doc = "The space inside every cell; the sides given are set."
    )]
    pub padding: Option<CellPadding>,
    #[tag(
        json = "style",
        default_ = "null",
        doc = "The id of a table style of the document."
    )]
    pub style: Option<String>,
    #[tag(
        json = "clear",
        default_ = "[]",
        enum_ = "width,layout,alignment,borders,cell_spacing,padding,style",
        doc = "Properties to remove, so that the table has its style's; the column widths cannot be removed."
    )]
    pub clear: Vec<String>,
}

impl Spec for FormatTable {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opTableFormat is table.format's entry in the operation table.
pub(crate) fn op_table_format() -> OpDef {
    OpDef {
        name: "table.format".into(),
        new: Some(Rc::new(|| Box::new(FormatTable::default()))),
        rules: format_table_rules(),
        normalize: Some(Rc::new(normalize_format_table)),
        ..Default::default()
    }
}

impl Env {
    /// tableStyleExists reports whether the styles part beside the main
    /// document declares a table style with id.
    pub(crate) fn table_style_exists(&self, id: &str) -> (bool, bool) {
        let Some(x) = self.part(&self.sibling_part("styles.xml")) else {
            return (false, false);
        };
        let mut found = false;
        if let Some(root) = x.root() {
            root.walk(&mut |n| {
                if found {
                    return false;
                }
                if docx_model::is_w(n, "style")
                    && docx_model::attr_or(n, "type") == "table"
                    && docx_model::attr_or(n, "styleId") == id
                {
                    found = true;
                }
                true
            });
        }
        (found, true)
    }

    /// siblingPart is the part named name in the main document part's folder
    /// ("word/styles.xml" beside "word/document.xml").
    pub(crate) fn sibling_part(&self, name: &str) -> String {
        let part = self.work().document_part();
        let main = part.strip_prefix('/').unwrap_or(part);
        match main.rfind('/') {
            Some(i) => format!("{}{name}", &main[..=i]),
            None => name.to_string(),
        }
    }
}

/// tableClears are the table properties clear removes, by field.
pub(crate) static TABLE_CLEARS: LazyLock<std::collections::BTreeMap<String, String>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("alignment".into(), "jc".into()),
            ("borders".into(), "tblBorders".into()),
            ("cell_spacing".into(), "tblCellSpacing".into()),
            ("layout".into(), "tblLayout".into()),
            ("padding".into(), "tblCellMar".into()),
            ("style".into(), "tblStyle".into()),
            ("width".into(), "tblW".into()),
        ])
    });

impl FormatTable {
    /// sets reports whether the format sets any table property (rather than
    /// only clearing).
    pub(crate) fn sets(&self) -> bool {
        self.width.is_some()
            || self.layout.is_some()
            || self.alignment.is_some()
            || self.borders.is_some()
            || self.cell_spacing.is_some()
            || self.padding.is_some()
            || self.style.is_some()
    }
}

impl FormatTable {
    /// Run formats a table (tables.rs format_table): its width, layout,
    /// alignment, borders, cell spacing, default cell margins and style in
    /// w:tblPr, and its column widths in w:tblGrid, each recorded as a
    /// property change (w:tblPrChange, w:tblGridChange); direct mode accepts
    /// them. A container with a pending change is refused, as are column
    /// widths that do not match the grid and a style the document does not
    /// declare.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (main, _) = env.main()?;
        let f = &*self;
        if let Some(style) = &f.style {
            let (found, has_styles) = env.table_style_exists(style);
            if !has_styles {
                return Err(reject(
                    "not_found",
                    "style",
                    format!(
                        "table style {} not found: the document has no styles part",
                        gostd::fmt::q(style)
                    ),
                ));
            }
            if !found {
                return Err(reject(
                    "not_found",
                    "style",
                    format!(
                        "table style {} not found: the document declares no table style with that id",
                        gostd::fmt::q(style)
                    ),
                ));
            }
        }
        let t = env.resolve_table(&self.at)?;
        if t.row.is_some() || t.cell.is_some() {
            return Err(reject(
                "not_found",
                "at",
                format!("{} does not name a table", self.at),
            ));
        }
        let tbl = t.table.expect("a resolved address names a table");
        let grid = docx_model::child_w(tbl, "tblGrid");
        let mut cols = Vec::new();
        if let Some(widths) = &f.column_widths {
            let Some(grid) = grid else {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "{} has no grid (w:tblGrid): its column widths cannot be set",
                        self.at
                    ),
                ));
            };
            cols = children_w(grid, "gridCol");
            if cols.len() != widths.len() {
                return Err(reject(
                    "operation_failed",
                    "column_widths",
                    format!(
                        "column_widths has {} values; the table grid has {} columns",
                        widths.len(),
                        cols.len()
                    ),
                ));
            }
            if pending_record(grid, "tblGridChange") {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "the grid of {} has a pending change (w:tblGridChange); accept or reject it first",
                        self.at
                    ),
                ));
            }
        }
        let tbl_pr = docx_model::child_w(tbl, "tblPr");
        if pending_record(tbl_pr, "tblPrChange") {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "{} has a pending property change (w:tblPrChange); accept or reject it first",
                    self.at
                ),
            ));
        }
        let h = env.work().target(&main, &self.at, tbl);
        if let (Some(widths), Some(grid)) = (&f.column_widths, grid) {
            let w = PropWriter {
                h: h.clone(),
                bag: Some(grid),
            };
            env.reviser().property(&h, grid, &mut || {
                for (i, (&c, width)) in cols.iter().zip(widths).enumerate() {
                    w.twips_attr(c, "w", width.0, &cli::index("column_widths", i as i64))?;
                }
                Ok(())
            })?;
            grid_record_markup(&h, grid)?;
        }
        let (tbl_pr, created) = match tbl_pr {
            Some(n) => (n, false),
            None if !f.sets() => return Ok(()),
            None => (insert_tbl_pr(env, &main, tbl)?, true),
        };
        let w = PropWriter {
            h: h.clone(),
            bag: Some(tbl_pr),
        };
        env.reviser().property(&h, tbl_pr, &mut || f.apply(&w))?;
        drop_if_empty(&h, tbl_pr, created)
    }
}

impl FormatTable {
    /// apply writes the table format into w:tblPr.
    pub(crate) fn apply(&self, w: &PropWriter) -> std::result::Result<(), gostd::Error> {
        if let Some(width) = &self.width {
            w.width(w.bag, "tblW", width, "width")?;
        }
        if let Some(layout) = &self.layout {
            let n = w.ensure(w.bag, "tblLayout")?;
            w.set(n, "type", layout)?;
        }
        if let Some(alignment) = &self.alignment {
            w.align(alignment)?;
        }
        if let Some(style) = &self.style {
            w.val("tblStyle", style)?;
        }
        if let Some(padding) = &self.padding {
            w.padding("tblCellMar", padding)?;
        }
        if let Some(borders) = &self.borders {
            w.borders("tblBorders", borders)?;
        }
        if let Some(points) = self.cell_spacing {
            w.width(
                w.bag,
                "tblCellSpacing",
                &TableWidth::Points(points),
                "cell_spacing",
            )?;
        }
        w.clears(&self.clear, &TABLE_CLEARS)
    }
}

/// gridRecordMarkup trims a new w:tblGridChange to its schema: CT_Markup
/// carries an id only, no author or date (the Reviser stamps every record
/// with all three).
pub(crate) fn grid_record_markup(
    h: &Rc<ooxml_edit::Handle>,
    grid: Node,
) -> std::result::Result<(), gostd::Error> {
    let Some(rec) = docx_model::child_w(grid, "tblGridChange").filter(|&rec| h.created(rec)) else {
        return Ok(());
    };
    let w = PropWriter {
        h: h.clone(),
        bag: Some(grid),
    };
    for a in ["author", "date"] {
        w.unset(rec, a)?;
    }
    Ok(())
}

/// insertTblPr gives a table without one an empty w:tblPr, first after
/// any range markup before its grid and rows (CT_Tbl).
pub(crate) fn insert_tbl_pr(
    env: &Env,
    part: &str,
    tbl: Node,
) -> std::result::Result<Node, gostd::Error> {
    let core = env.work().core();
    let name = tbl.name();
    let prefix = name.strip_suffix("tbl").unwrap_or(name);
    let n = match core
        .parse(
            tbl,
            format!("<{prefix}tblPr/>").as_bytes(),
            &Default::default(),
        )
        .as_deref()
    {
        Ok(&[n]) => n,
        _ => {
            return Err(reject(
                "unreadable_target",
                "at",
                "the table's properties cannot be written",
            ));
        }
    };
    let before = tbl.elements().into_iter().find(|&c| {
        ["tblGrid", "tr", "sdt", "customXml"]
            .iter()
            .any(|l| docx_model::is_w(c, l))
    });
    let pos = match before {
        Some(b) => ooxml_edit::before(b),
        None => ooxml_edit::into(tbl),
    };
    core.insert(part, pos, n, &[])?;
    Ok(n)
}
