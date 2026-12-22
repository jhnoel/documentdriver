use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// setHyperlinks writes want as the hyperlinks of the shape at at
/// (resolved through aliases) and returns its address when it wrote
/// anything (docs/contract.md §3, Hyperlinks). A list equal to the
/// effective one read shows (names, cells and order) writes nothing,
/// inherited or not, on any shape a page holds (a guide or a
/// container included: nothing is written). Otherwise it is refused,
/// operation_failed, for a guide shape, a container, list or callout
/// (at), a shape whose master stores Hyperlink rows (hyperlinks:
/// replacing the inherited rows on the instance would pin or hide
/// them, which is deferred) and
/// a shape whose own Hyperlink cells are bound to formulas (the
/// formula refusal form at hyperlinks). An address no hyperlink of the
/// shape stores (as read shows it) is new and must pass newAddressOK
/// (invalid_operation at hyperlinks[i].address, rulings F3 and R5); a
/// stored one is kept whatever it is (R4). Else the shape's own Hyperlink
/// section is replaced by want, or removed when want is empty. A
/// missing shape is not_found at at, an unreadable page part
/// unreadable_target.
pub(crate) fn set_hyperlinks(ws: &vsdx_edit::Workspace, at: &str, want: &[HyperlinkSpec], aliases: &std::collections::BTreeMap<String, String>) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}

/// hyperlinksEqual reports whether want, with its default row names,
/// is the effective list cur in order, every cell equal, with no cell
/// of cur left out of read (a boolean that does not parse).
pub(crate) fn hyperlinks_equal(want: &[HyperlinkSpec], cur: &[vsdx_inherit::Hyperlink]) -> bool {
    todo!()
}

/// hyperlinkFormulas returns the shape's own Hyperlink cells that are
/// bound to a formula (a stored F other than Inh and No Formula), named
/// as read --detail full names them (Hyperlink.Row_1.Address), in row
/// and vsd.HyperlinkCells order.
pub(crate) fn hyperlink_formulas(s: Option<&vsdx_inherit::Shape>) -> Vec<FormulaCell> {
    todo!()
}

/// linkBool returns the stored form of a boolean Hyperlink cell.
pub(crate) fn link_bool(b: bool) -> String {
    todo!()
}

/// checkNewAddresses returns the fault of the first address of want
/// that is new (no hyperlink of cur, the shape's effective list, stores
/// it) and outside newAddressOK, at hyperlinks[i].address.
pub(crate) fn check_new_addresses(want: &[HyperlinkSpec], cur: &[vsdx_inherit::Hyperlink]) -> std::result::Result<(), gostd::Error> {
    todo!()
}
