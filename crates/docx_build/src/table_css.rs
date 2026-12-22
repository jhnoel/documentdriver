use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// scope is the element a style belongs to.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Scope {
    #[default]
    ScopeTable = 0,
    ScopeRow = 1,
    ScopeCell = 2,
}

/// tableCSS writes css into bag, the element's w:tblPr, w:trPr or w:tcPr.
pub(crate) fn table_css(h: &Rc<ooxml_edit::Handle>, bag: Node, sc: Scope, css: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// cssWriter writes one element's style.
#[derive(Clone)]
pub(crate) struct CssWriter {
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) bag: Node,
    pub(crate) sc: Scope,
}

impl CssWriter {
    /// in refuses name unless the element is one of scopes.
    pub(crate) fn in_(&self, name: &str, scopes: &[Scope]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// decl applies one CSS declaration to the current table, row or cell
    /// scope; a length or percentage is written in the form of the part's
    /// conformance class (model.NewTwips, model.FormatPercent).
    pub(crate) fn decl(&self, name: &str, v: &str, all: &std::collections::BTreeMap<String, String>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// width writes a preferred width: auto, a percentage or points, a
    /// percentage or a length (auto's zero too) in the form of the part's
    /// conformance class (model.FormatPercent, model.NewTwips: Strict a
    /// percentage, a universal measure in points; Transitional fiftieths,
    /// twips).
    pub(crate) fn width(&self, tag: &str, v: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// side writes one side's attributes in the table's or the cell's
    /// container of sides, left and right named as the part's conformance
    /// class spells them (model.Side: start and end in a Strict part).
    pub(crate) fn side(&self, table_tag: &str, cell_tag: &str, side: &str, kv: &[&str]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// attrs ensures the property tag and sets its attributes.
    pub(crate) fn attrs(&self, tag: &str, kv: &[&str]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// ensure returns the property tag, created where it belongs.
    pub(crate) fn ensure(&self, tag: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

/// setAttrs sets attribute pairs kv on element e, returning the first error.
pub(crate) fn set_attrs(h: &ooxml_edit::Handle, e: impl Into<Option<Node>>, kv: &[String]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// RowPropertyOrder is the order Word writes row properties in: CT_TrPrBase
/// is a repeated choice, which fixes no order (the table operations write
/// them in the same order).
pub static ROW_PROPERTY_ORDER: &'static [&'static str] = &[
    "cnfStyle",
    "divId",
    "gridBefore",
    "gridAfter",
    "wBefore",
    "wAfter",
    "cantSplit",
    "trHeight",
    "tblHeader",
    "tblCellSpacing",
    "jc",
    "hidden",
    "ins",
    "del",
    "trPrChange",
];

/// ensureRow returns w:trPr's child w:tag, placing a new one before the
/// first child RowPropertyOrder puts after it.
pub(crate) fn ensure_row(h: &ooxml_edit::Handle, tr_pr: impl Into<Option<Node>>, tag: &str) -> std::result::Result<Node, gostd::Error> {
    todo!()
}

/// zero spells a zero margin one way ("0" or "0pt").
pub(crate) fn zero(v: &str) -> String {
    todo!()
}

/// number parses a finite, non-negative decimal.
pub(crate) fn number(s: &str) -> Option<f64> {
    todo!()
}

/// points converts a length in points to whole twips.
pub(crate) fn points(name: &str, v: &str) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// hexColor reads #RRGGBB as RRGGBB.
pub(crate) fn hex_color(v: &str) -> Option<String> {
    todo!()
}

/// borderStyles maps the border styles read writes to w:val.
pub(crate) static BORDER_STYLES: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("dashed", "dashed"),
    ("dotted", "dotted"),
    ("double", "double"),
    ("none", "nil"),
    ("solid", "single"),
]));

/// border reads "<width>pt <style> <color>" (color #RRGGBB or
/// currentColor) as w:val, w:sz (eighths of a point) and w:color.
pub(crate) fn border(name: &str, v: &str) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}
