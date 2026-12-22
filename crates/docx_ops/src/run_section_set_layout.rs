use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetSectionLayout is section.set_layout (docxdriver's set_section_layout).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SetSectionLayout {
    #[tag(json = "at", doc = "The section: section:<paraId> as read shows it, section:final, section:N (positional) or section:$name; section 1 when omitted.", default_ = "null")]
    pub at: Option<SectionAddress>,
    #[tag(json = "page_size", default_ = "null", enum_ = "letter,legal,a4,a3,a5")]
    pub page_size: Option<String>,
    #[tag(json = "width", default_ = "null")]
    pub width: Option<Points>,
    #[tag(json = "height", default_ = "null")]
    pub height: Option<Points>,
    #[tag(json = "orientation", default_ = "null", enum_ = "portrait,landscape", schema = "w:ST_PageOrientation")]
    pub orientation: Option<String>,
    #[tag(json = "columns", default_ = "null")]
    pub columns: Option<Whole>,
    #[tag(json = "column_spacing", default_ = "null")]
    pub column_spacing: Option<Points>,
    #[tag(json = "column_widths", default_ = "null")]
    pub column_widths: Option<Vec<Points>>,
    #[tag(json = "column_separator", default_ = "null")]
    pub column_separator: Option<bool>,
    #[tag(json = "break_type", default_ = "null", enum_ = "nextPage,continuous,oddPage,evenPage,nextColumn", schema = "w:ST_SectionMark")]
    pub break_type: Option<String>,
    #[tag(json = "page_number_format", default_ = "null", enum_ = "decimal,upperRoman,lowerRoman,upperLetter,lowerLetter", schema = "w:ST_NumberFormat")]
    pub page_number_format: Option<String>,
    #[tag(json = "page_number_start", default_ = "null")]
    pub page_number_start: Option<Whole>,
    #[tag(json = "page_number_continue", default_ = "null")]
    pub page_number_continue: Option<bool>,
}

impl Spec for SetSectionLayout {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSectionSetLayout is section.set_layout's entry in the operation table.
// PORT: the Go variable opSectionSetLayout (run_section_set_layout.go:30); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_section_set_layout() -> OpDef {
    todo!()
}

/// pageSizes are the named page sizes in twips (width, height, portrait).
pub(crate) static PAGE_SIZES: LazyLock<std::collections::BTreeMap<&'static str, [i64; 2]>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("a3", [16838, 23811]),
    ("a4", [11906, 16838]),
    ("a5", [8391, 11906]),
    ("legal", [12240, 20160]),
    ("letter", [12240, 15840]),
]));

/// satAdd returns the saturating sum of a and b.
pub(crate) fn sat_add(a: i64, b: i64) -> i64 {
    todo!()
}

/// satMul returns the saturating product of a and b.
pub(crate) fn sat_mul(a: i64, b: i64) -> i64 {
    todo!()
}

/// layoutPlan is what the operation writes, worked out before any change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LayoutPlan {
    pub(crate) w: i64,
    pub(crate) h: i64,
    pub(crate) orient: String,
    pub(crate) count: i64,
    pub(crate) gap: i64,
    pub(crate) change_size: bool,
    pub(crate) change_columns: bool,
}

impl SetSectionLayout {
    /// plan works out the page size and the columns (layout.rs
    /// set_section_layout) and refuses columns that do not fit the text area.
    pub(crate) fn plan(&self, sect: impl Into<Option<Node>>, label: &str) -> std::result::Result<LayoutPlan, gostd::Error> {
        todo!()
    }

    /// Run sets the section's page size and orientation, columns, break type
    /// and page numbering (layout.rs set_section_layout). A section with a
    /// pending property change is refused in direct mode, and in track mode
    /// when another author made it; track mode records the properties before
    /// the change in a w:sectPrChange, direct mode accepts it.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// apply writes the layout into sect.
    pub(crate) fn apply(&self, h: &ooxml_edit::Handle, sect: impl Into<Option<Node>>, p: &LayoutPlan) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
