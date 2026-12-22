use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FormatTable is table.format (docxdriver's format_table).
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct FormatTable {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "format")]
    pub format: TableFormat,
}

impl Spec for FormatTable {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTableFormat is table.format's entry in the operation table.
// PORT: the Go variable opTableFormat (run_table_format.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_table_format() -> OpDef {
    todo!()
}

impl Env {
    /// tableStyleExists reports whether the styles part beside the main
    /// document declares a table style with id.
    pub(crate) fn table_style_exists(&self, id: &str) -> (bool, bool) {
        todo!()
    }

    /// siblingPart is the part named name in the main document part's folder
    /// ("word/styles.xml" beside "word/document.xml").
    pub(crate) fn sibling_part(&self, name: &str) -> String {
        todo!()
    }
}

/// tableClears are the table properties clear removes, by field.
pub(crate) static TABLE_CLEARS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("alignment", "jc"),
    ("borders", "tblBorders"),
    ("cell_spacing", "tblCellSpacing"),
    ("layout", "tblLayout"),
    ("padding", "tblCellMar"),
    ("style", "tblStyle"),
    ("width", "tblW"),
]));

impl TableFormat {
    /// sets reports whether the format sets any table property (rather than
    /// only clearing).
    pub(crate) fn sets(&self) -> bool {
        todo!()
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
        todo!()
    }
}

impl TableFormat {
    /// apply writes the table format into w:tblPr.
    pub(crate) fn apply(&self, w: &PropWriter) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// gridRecordMarkup trims a new w:tblGridChange to its schema: CT_Markup
/// carries an id only, no author or date (the Reviser stamps every record
/// with all three).
pub(crate) fn grid_record_markup(h: &Rc<ooxml_edit::Handle>, grid: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// insertTblPr gives a table without one an empty w:tblPr, first after
/// any range markup before its grid and rows (CT_Tbl).
pub(crate) fn insert_tbl_pr(env: &Env, part: &str, tbl: Node) -> std::result::Result<Node, gostd::Error> {
    todo!()
}
