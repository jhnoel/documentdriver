use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// revisionRangeMarkers are the local names of the WordprocessingML
/// revision range markers (ruling B56): w:moveFromRangeStart/End,
/// w:moveToRangeStart/End and the w:customXml…RangeStart/End pairs. Their
/// w:id is in the revision id space for the floor new revision ids are
/// numbered above. The list is read from the generated wml schema table
/// (revisionRangeMarkerNames), never written by hand.
// PORT: the Go variable revisionRangeMarkers (rangemarkers.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn revision_range_markers() -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// revisionRangeMarkerNames returns the revision range markers of the
/// schema's range markup (EG_RangeMarkupElements, which the generated
/// table flattens into every block container; w:CT_Body is read): each
/// child X…Start whose partner X…End is a child too and whose complex type
/// requires a w:author, as a tracked change does (w:CT_TrackChange,
/// w:CT_MoveBookmark); the Start and its End are both markers. Bookmarks,
/// comment ranges and permission ranges carry no author and are left out.
pub(crate) fn revision_range_marker_names() -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// requiresAuthor reports whether the WordprocessingML complex type ctype
/// has a required w:author attribute.
pub(crate) fn requires_author(ctype: &str) -> bool {
    todo!()
}

/// isRevisionRangeMarker reports whether n is a revision range marker
/// element (revisionRangeMarkers, as model.IsW: by local name in no
/// namespace or WordprocessingML).
pub(crate) fn is_revision_range_marker(n: impl Into<Option<Node>>) -> bool {
    todo!()
}
