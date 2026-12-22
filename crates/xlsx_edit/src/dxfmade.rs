use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// dxfsInput is the dxfs list as the plan found it, recorded before the
/// plan's first dxf append.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct DxfsInput {
    /// recorded is set once the rest is.
    pub(crate) recorded: bool,
    /// entries is the number of its entries (sml.Entries); a dxfId at or
    /// above it names an entry this plan appended.
    pub(crate) entries: i64,
    /// list is whether the styles part had a dxfs element, and xml its
    /// bytes as stored.
    pub(crate) list: bool,
    pub(crate) xml: String,
}

impl Styles {
    /// recordDxfs records the dxfs list as it is now in dxfsIn, once: WithDxf
    /// calls it before its first append, when the list still holds the
    /// input's entries only. The part must be open.
    pub(crate) fn record_dxfs(&self) {
        todo!()
    }
}

impl Workspace {
    /// dropMadeDxfs removes the trailing dxfs entries this plan appended
    /// that nothing names at the end of the plan (dxfNamed), restoring the
    /// list as the input had it when all of them go, and the styles part
    /// itself when the plan added it and it is DefaultStyles again. It does
    /// nothing when the plan appended no dxf. Finish calls it before the
    /// sheets are flushed, while their overlays hold what the plan wrote.
    pub(crate) fn drop_made_dxfs(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// dropAddedStyles deletes the styles part this plan added
    /// (addStylesPart), its workbook relationship and its content type
    /// override, when the part holds DefaultStyles again: nothing the plan
    /// appended to it is left.
    pub(crate) fn drop_added_styles(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// dxfNamed returns the dxfIds of at least from that the plan's writes
    /// name: an attribute named dxfId, or ending in DxfId (a table's
    /// headerRowDxfId), in a tag the plan wrote. The texts looked at are the
    /// elements an open sheet's overlay holds (and the whole text of an
    /// open sheet the plan added or rewrote), and every part other than the
    /// styles part that the plan added or changed. A tag naming an id is the
    /// plan's unless the input held the same tag, byte for byte, in the same
    /// place (the element the overlay replaced, or the part's original): an
    /// entry at or above from did not exist in the input, so an input
    /// reference to one was dangling, and a rule the plan kept as it was
    /// does not keep a made entry alive. A text that cannot be lexed names
    /// every id.
    pub(crate) fn dxf_named(&self, from: i64) -> std::result::Result<std::collections::BTreeMap<i64, bool>, gostd::Error> {
        todo!()
    }
}

/// scanDxfTags calls fn with each tag of src (a part or a run of whole
/// elements) that has an attribute named dxfId or ending in DxfId whose
/// value is an index of at least from, and those indexes, in document
/// order; it reports false when src cannot be lexed.
pub(crate) fn scan_dxf_tags(src: &str, from: i64, fn_: &mut dyn FnMut(&str, &[i64])) -> bool {
    todo!()
}
