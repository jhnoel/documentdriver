use ooxml_tree::Node;
use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;

/// revisionRangeMarkers are the local names of the WordprocessingML
/// revision range markers (ruling B56): w:moveFromRangeStart/End,
/// w:moveToRangeStart/End and the w:customXml…RangeStart/End pairs. Their
/// w:id is in the revision id space for the floor new revision ids are
/// numbered above. The list is read from the generated wml schema table
/// (revisionRangeMarkerNames), never written by hand.
pub(crate) fn revision_range_markers() -> &'static BTreeSet<String> {
    static V: LazyLock<BTreeSet<String>> = LazyLock::new(revision_range_marker_names);
    &V
}

/// revisionRangeMarkerNames returns the revision range markers of the
/// schema's range markup (EG_RangeMarkupElements, which the generated
/// table flattens into every block container; w:CT_Body is read): each
/// child X…Start whose partner X…End is a child too and whose complex type
/// requires a w:author, as a tracked change does (w:CT_TrackChange,
/// w:CT_MoveBookmark); the Start and its End are both markers. Bookmarks,
/// comment ranges and permission ranges carry no author and are left out.
pub(crate) fn revision_range_marker_names() -> BTreeSet<String> {
    let m = ooxml_schema::content_model("w:CT_Body").unwrap_or_default();
    let children: HashSet<&str> = m
        .children
        .iter()
        .filter(|c| c.prefix == "w")
        .map(|c| c.local)
        .collect();
    let mut out = BTreeSet::new();
    for c in m.children {
        let Some(stem) = c.local.strip_suffix("Start") else {
            continue;
        };
        let end = format!("{stem}End");
        if c.prefix != "w" || !children.contains(end.as_str()) || !requires_author(c.type_) {
            continue;
        }
        out.insert(c.local.into());
        out.insert(end);
    }
    out
}

/// requiresAuthor reports whether the WordprocessingML complex type ctype
/// has a required w:author attribute.
pub(crate) fn requires_author(ctype: &str) -> bool {
    ooxml_schema::content_model(ctype).is_some_and(|m| {
        m.attrs
            .iter()
            .any(|a| a.prefix == "w" && a.local == "author" && a.required)
    })
}

/// isRevisionRangeMarker reports whether n is a revision range marker
/// element (revisionRangeMarkers, as model.IsW: by local name in no
/// namespace or WordprocessingML).
pub(crate) fn is_revision_range_marker(n: impl Into<Option<Node>>) -> bool {
    let Some(n) = n.into() else { return false };
    docx_model::is_element(n)
        && revision_range_markers().contains(n.local())
        && docx_model::is_w(n, n.local())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The schema-derived list is the twelve revision range markers ruling
    /// B56 names, and no bookmark, comment or permission range.
    #[test]
    fn revision_range_markers_of_the_schema() {
        let got: Vec<String> = revision_range_marker_names().into_iter().collect();
        assert_eq!(
            got,
            [
                "customXmlDelRangeEnd",
                "customXmlDelRangeStart",
                "customXmlInsRangeEnd",
                "customXmlInsRangeStart",
                "customXmlMoveFromRangeEnd",
                "customXmlMoveFromRangeStart",
                "customXmlMoveToRangeEnd",
                "customXmlMoveToRangeStart",
                "moveFromRangeEnd",
                "moveFromRangeStart",
                "moveToRangeEnd",
                "moveToRangeStart",
            ]
        );
    }
}
