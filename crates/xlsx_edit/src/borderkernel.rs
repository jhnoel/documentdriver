use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// edgeNames are a border's four edges in CT_Border order, as
/// transitional files write them; Strict files write start and end for
/// left and right (strictEdges).
pub(crate) static EDGE_NAMES: &'static [&'static str] = &["left", "right", "top", "bottom"];

pub(crate) static STRICT_EDGES: &'static [&'static str] = &["start", "end", "top", "bottom"];

/// formatBorder plans xf's border with every edge set to f.Border (a
/// ST_BorderStyle value; "none" writes empty edges, Excel's form of no
/// border) in f.BorderColor (RRGGBB, or the automatic colour Excel
/// writes as indexed 64 when nil), and updates e and p. The base border
/// keeps its attributes and its diagonal, vertical and horizontal
/// children; its edges are replaced, named start and end when the base
/// names them so, or names neither and the part is Strict. A workbook
/// with no borders gets its first one.
pub(crate) fn format_border(t: &xlsx_cellfmt::Lists, e: &mut StyleElement, p: &mut StylePlan, f: &CellFormat) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// borderEdges writes the four edges named names with style (empty
/// elements for none) in color (RRGGBB) or the automatic colour, then an
/// empty diagonal when diagonal is set.
pub(crate) fn border_edges(names: &[String], style: &str, color: Option<&String>, diagonal: bool) -> std::result::Result<String, gostd::Error> {
    todo!()
}
