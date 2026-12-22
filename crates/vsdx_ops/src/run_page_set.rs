use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// resolvePage returns the page address at names, resolving $alias
/// (with what may follow it) through ResolveAlias: a resolved
/// address that is no page (a shape, layer, prop or field suffix
/// that names one) is operation_failed at at.
pub(crate) fn resolve_page(at: &str, aliases: &std::collections::BTreeMap<String, String>) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// sizeInches returns the plan size in inches (units pt or in).
pub(crate) fn size_inches(size: &[f64], units: &str) -> (f64, f64) {
    todo!()
}

/// shownSize returns the plan size in inches, keeping the stored
/// width or height (oldW, oldH inches) where the plan's value is the
/// one read shows for it in the plan's units (vsd.SameShown over
/// vsd.ShowInches), so read's size sent back writes nothing.
pub(crate) fn shown_size(size: &[f64], units: &str, old_w: f64, old_h: f64) -> (f64, f64) {
    todo!()
}

/// sizeOkay reports whether size is two finite positive numbers.
pub(crate) fn size_okay(size: &[f64]) -> bool {
    todo!()
}

/// orientationOf returns the shape of a w by h inch page.
pub(crate) fn orientation_of(w: f64, h: f64) -> String {
    todo!()
}

/// orientationInt returns the print value of an orientation.
pub(crate) fn orientation_int(o: &str) -> i64 {
    todo!()
}

/// openDoc opens the workspace package for styles and part names.
pub(crate) fn open_doc(ws: &vsdx_edit::Workspace) -> std::result::Result<(Rc<vsdx_doc::Document>, Rc<vsdx_inherit::Resolver>), gostd::Error> {
    todo!()
}

/// pagesPartName returns the pages.xml part of the drawing.
pub(crate) fn pages_part_name(ws: &vsdx_edit::Workspace, d: &vsdx_doc::Document) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// shapeIDOf returns the stored ID of a Shape or Page element.
pub(crate) fn shape_id_of(n: Node) -> Option<u32> {
    todo!()
}

/// pageElem returns the dup-th Page with stored ID id in root.
pub(crate) fn page_elem(root: Node, id: u32, dup: i64) -> Option<Node> {
    todo!()
}

/// pageSheetOf returns the PageSheet child of a Page element.
pub(crate) fn page_sheet_of(elem: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

/// pageFacts returns the effective size and print value of a sheet.
pub(crate) fn page_facts(r: &vsdx_inherit::Resolver, page_sheet: impl Into<Option<Node>>) -> (f64, f64, bool, i64) {
    todo!()
}

/// inheritedPrint returns the effective print of a new page.
pub(crate) fn inherited_print(r: &vsdx_inherit::Resolver) -> i64 {
    todo!()
}

/// pagePartOf resolves the contents part of a Page element.
pub(crate) fn page_part_of(ws: &vsdx_edit::Workspace, pages_part: &str, elem: impl Into<Option<Node>>) -> String {
    todo!()
}

/// topObjects returns the top-level object addresses on contents.
pub(crate) fn top_objects(contents: impl Into<Option<Document>>, container: &str) -> Vec<String> {
    todo!()
}

/// staleDependents returns "addr Cell" for ThePage! dependents.
pub(crate) fn stale_dependents(contents: impl Into<Option<Document>>, container: &str, w_changed: bool, h_changed: bool) -> Vec<String> {
    todo!()
}

/// formulaOK reports whether f is in the decision (c) allow list.
pub(crate) fn formula_ok(f: &str) -> bool {
    todo!()
}

/// unwritableCells returns the first cell of names outside the
/// allow list, for the formula refusal form.
pub(crate) fn unwritable_cells(page_sheet: impl Into<Option<Node>>, names: &[String]) -> Vec<FormulaCell> {
    todo!()
}

impl PageSetSpec {
    /// Run applies page.set (decision 6): size and orientation, then
    /// background and background_page, then layers (setPageLayers).
    /// Changed: the page when it wrote, and the objects whose layers read
    /// shows differently; deleted: the layer addresses that no longer
    /// resolve (a deleted layer, a renamed layer's old name).
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, src: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }

    /// runSize applies page.set's size and orientation.
    pub(crate) fn run_size(&self, ws: &vsdx_edit::Workspace, aliases: &std::collections::BTreeMap<String, String>, units: &str, _arg3: &dyn ids::Source) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// orientationMismatch is the invalid_operation at orientation for a
/// size that contradicts the orientation asked for; a square size
/// (shape "") takes no orientation.
pub(crate) fn orientation_mismatch(size: &[f64], shape: &str, asked: &str) -> cli::Error {
    todo!()
}
