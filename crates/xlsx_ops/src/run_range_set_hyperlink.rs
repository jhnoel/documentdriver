use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeSetHyperlink is range.set_hyperlink.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeSetHyperlink {
    #[tag(json = "at", doc = "The cell or area the link covers: Budget!A1, Budget!B2:C3 (as read lists it in hyperlinks).")]
    pub at: RangeAddress,
    #[tag(json = "url", doc = "An http, https, mailto or tel URL: https://example.com/docs. The url the link at at already stores is kept as read shows it, whatever its scheme.")]
    pub url: Option<String>,
    #[tag(json = "location", doc = "Without url, a place in the workbook: a sheet-qualified cell or range (Budget!A1) or a defined name. With url, a place in the target (a fragment).")]
    pub location: Option<String>,
    #[tag(json = "display", doc = "The link's display text attribute; the cell's value is not changed.")]
    pub display: Option<String>,
    #[tag(json = "tooltip", doc = "The text shown when the pointer rests on the link.")]
    pub tooltip: Option<String>,
}

impl Spec for RangeSetHyperlink {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRangeSetHyperlink is range.set_hyperlink's entry in the operation table.
// PORT: the Go variable opRangeSetHyperlink (run_range_set_hyperlink.go:26); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_set_hyperlink() -> OpDef {
    todo!()
}

impl RangeSetHyperlink {
    /// Run writes one <hyperlink ref=at> to the sheet's hyperlinks element
    /// (created where the schema puts it), replacing every hyperlink whose
    /// range lies inside at; one whose range crosses at is operation_failed
    /// (LinksInside). With url it names an external hyperlink relationship:
    /// the replaced link's own when that already targets url, else a new
    /// one. A url other than the one the link at at's range already
    /// targets is new and must pass SafeLinkURL (invalid_operation at url,
    /// rulings F3 and R5); the stored one is kept whatever it is (R4). A
    /// relationship a replaced link named that nothing else in the
    /// sheet names any more is removed. Writing the hyperlink read shows
    /// (one link with at's range and the same fields) is a no-op. Without
    /// url, a new location must name a sheet the workbook has or a defined
    /// name; the location the link at at's range already stores is kept as
    /// it is, whatever it names (contract section 10: a dangling link the
    /// input had never blocks a change to its display or tooltip).
    /// Changed: the range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// sheetLinks returns s's hyperlinks element as it stands ("" for none)
/// and its links. One that sheet.ReadHyperlinks cannot read (two
/// elements, a child other than hyperlink) makes the op's target
/// unreadable.
pub(crate) fn sheet_links(s: &xlsx_edit::Sheet) -> std::result::Result<(String, xlsx_sheet::HyperlinkList), gostd::Error> {
    todo!()
}

/// linkTarget returns the target of relationship rid when it is an
/// external hyperlink relationship (ok false otherwise, and for rid "").
pub(crate) fn link_target(s: &xlsx_edit::Sheet, rid: &str) -> std::result::Result<Option<String>, gostd::Error> {
    todo!()
}

/// linkRelsErr is the sheet's relationships failing to parse, or a new
/// relationships part that the content types cannot register: the op's
/// target cannot be edited safely.
pub(crate) fn link_rels_err(err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// dropUnusedLinkRels removes the relationship of each link at the
/// indexes removed from list that no link left and no other element of
/// the sheet names (keep is the id the new link uses, "" for none). A
/// relationship of another type, or one the sheet does not have, is
/// left. Cost: one pass over the links and one over the sheet's other
/// elements, whatever the number removed.
pub(crate) fn drop_unused_link_rels(s: &xlsx_edit::Sheet, list: &xlsx_sheet::HyperlinkList, removed: &[i64], keep: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkLocation checks a location written without a url: a reference
/// to a range of a sheet the workbook has (model.ParseRef of it without
/// "$", which Excel stores), or the name of a defined name it has
/// (ignoring case). A reference whose sheet is missing, or a name the
/// workbook does not define, is not_found; a text with "!" that is not a
/// reference is invalid_operation; both at location.
pub(crate) fn check_location(env: &Env, loc: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
