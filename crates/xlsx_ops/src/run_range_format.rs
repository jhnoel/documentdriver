use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeFormat is range.format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeFormat {
    #[tag(json = "at", doc = "The range: Budget!A1:D10 (whole rows or columns format their row or column style).")]
    pub at: RangeAddress,
    #[tag(json = "number_format", doc = "An Excel format code: 0.00, #,##0, yyyy-mm-dd, @; General in any case is the built-in General.", chars = "xml")]
    pub number_format: Option<String>,
    #[tag(json = "bold")]
    pub bold: Option<bool>,
    #[tag(json = "italic")]
    pub italic: Option<bool>,
    #[tag(json = "underline", doc = "Single underline.")]
    pub underline: Option<bool>,
    #[tag(json = "color", doc = "Font colour, RRGGBB.")]
    pub color: Option<String>,
    #[tag(json = "fill", doc = "Solid fill colour, RRGGBB.")]
    pub fill: Option<String>,
    #[tag(json = "align", enum_ = "general,left,center,right,fill,justify,centerContinuous,distributed")]
    pub align: Option<String>,
    #[tag(json = "valign", enum_ = "top,center,bottom,justify,distributed")]
    pub valign: Option<String>,
    #[tag(json = "wrap", doc = "Wrap text.")]
    pub wrap: Option<bool>,
    #[tag(json = "border", doc = "Every edge of every cell (Excel's All Borders): thin, medium, thick, double, dashed, dotted, hair, the other Excel line styles, or none to remove them.")]
    pub border: Option<String>,
    #[tag(json = "border_color", doc = "The border colour, RRGGBB; with border (default: automatic).")]
    pub border_color: Option<String>,
}

impl Spec for RangeFormat {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRangeFormat is range.format's entry in the operation table.
// PORT: the Go variable opRangeFormat (run_range_format.go:33); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_format() -> OpDef {
    todo!()
}

impl RangeFormat {
    /// Run (chunk G8): for each cell of an area (existing or not), its s
    /// becomes Styles.WithFormat(s, format) (Sheet.SetCellStyle; a missing
    /// cell takes Sheet.DefaultStyle first). Whole rows set the row's s and
    /// customFormat="1" and restyle the row's existing cells; whole columns
    /// set the col runs' style (split as column.format does) and restyle
    /// existing cells in them. A row or column that already has the fields
    /// keeps its bytes: a row with customFormat whose style holds them, a row
    /// without one when style 0 and every col run's style hold them
    /// (columnsHold), and col runs whose style holds them (SetColumns keeps
    /// them whole and adds no empty col). An area over more than 100,000 cells is
    /// operation_failed (use whole rows or columns; approver ruling, V
    /// measures it). Changed: the range
    /// (an area only).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// columnsHold reports whether a row without a format of its own already
/// has f's fields: style 0 (columns without a style) and the style of
/// every styled col run hold them (Styles.Holds, which adds nothing to
/// the styles part). The sheet's cols are read as the plan has left
/// them; a run whose style does not parse does not hold.
pub(crate) fn columns_hold(s: &xlsx_edit::Sheet, st: &xlsx_edit::Styles, f: &xlsx_edit::CellFormat) -> std::result::Result<bool, gostd::Error> {
    todo!()
}
