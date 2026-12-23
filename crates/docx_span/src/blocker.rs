use crate::*;
use docx_model::LeafKind;
use ooxml_tree::Node;

/// blockerLabels are the structures a span op may not cross, by local name
/// in any namespace, with docxdriver's labels (typed.rs BLOCKERS): an edit
/// across one cannot keep it whole. The objects among them (drawings, note
/// references) count one character, so a selection that covers one is
/// visible in the selected text.
pub(crate) static BLOCKER_LABELS: &[(&str, &str)] = &[
    ("commentRangeEnd", "comment"),
    ("commentRangeStart", "comment"),
    ("commentReference", "comment"),
    ("drawing", "drawing"),
    ("endnoteReference", "note"),
    ("fldChar", "field"),
    ("fldSimple", "field"),
    ("footnoteReference", "note"),
    ("object", "drawing"),
    ("pict", "drawing"),
    ("sdt", "structured document tag"),
];

/// BlockerLabel returns the blocker label of element n alone, and whether
/// it is a blocker: one of docxdriver's blocking structures.
pub fn blocker_label(n: Node) -> Option<&'static str> {
    if !docx_model::is_element(n) {
        return None;
    }
    let local = n.local();
    BLOCKER_LABELS
        .iter()
        .find(|(name, _)| *name == local)
        .map(|&(_, label)| label)
}

/// Blocker returns the first of docxdriver's blocking structures in nodes
/// or anywhere below them, in document order (as docxdriver scans), and
/// its label.
pub fn blocker(nodes: &[Node]) -> Option<(&'static str, Node)> {
    nodes.iter().find_map(|u| {
        let mut found = None;
        u.walk(&mut |n| {
            if found.is_none() {
                found = blocker_label(n).map(|l| (l, n));
            }
            found.is_none()
        });
        found
    })
}

/// Unknown returns the paragraph content in nodes or below them that the
/// taxonomy does not name (model.KindUnknown), outside objects and
/// properties, in document order. Isolation never rewrites it; an
/// operation that would drop or rewrite the span's content (a direct
/// replacement) must keep each whole or refuse, while one that only marks
/// the span (a comment, a bookmark, a tracked deletion) leaves it as it is.
pub fn unknown(nodes: &[Node]) -> Vec<Node> {
    let mut out = Vec::new();
    for &u in nodes {
        collect_unknown(u, &mut out);
    }
    out
}

/// collect_unknown appends the unknown content at n or below it to out.
fn collect_unknown(n: Node, out: &mut Vec<Node>) {
    match docx_model::classify(n) {
        LeafKind::KindUnknown => out.push(n),
        LeafKind::KindWrapper => {
            let content = if docx_model::is_local(n, "AlternateContent") {
                docx_model::alternate_content_branch(n)
            } else {
                Some(n)
            };
            for c in content.into_iter().flat_map(|b| b.elements()) {
                collect_unknown(c, out);
            }
        }
        _ => {}
    }
}

impl Isolated {
    /// Blocker returns the first of docxdriver's blocking structures in the
    /// isolated span, and its label.
    pub fn blocker(&self) -> Option<(&'static str, Node)> {
        blocker(&self.units)
    }

    /// Unknown returns the unknown content in the isolated span (Unknown).
    pub fn unknown(&self) -> Vec<Node> {
        unknown(&self.units)
    }

    /// Crossed returns the first blocking structure the isolated span crosses
    /// the edge of (docxdriver's scan between the selection's paragraph-level
    /// anchors meets it): one that encloses some of the units but not all of
    /// them, and its label. A span wholly inside one (text in a content
    /// control) does not cross it.
    pub fn crossed(&self) -> Option<(&'static str, Node)> {
        for u in &self.units {
            let mut at = u.parent();
            while let Some(a) = at.filter(|&a| a != self.span.para) {
                if let Some(l) = blocker_label(a)
                    && self.units.iter().any(|&v| !docx_model::within(v, a))
                {
                    return Some((l, a));
                }
                at = a.parent();
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use crate::select::tests::one;

    // Unknown content is not a blocker.
    #[test]
    fn blocker_labels_the_first_structure() {
        for (content, want) in [
            (r#"<w:commentRangeStart w:id="0"/>"#, Some("comment")),
            ("<w:r><w:drawing/></w:r>", Some("drawing")),
            (
                r#"<w:r><w:footnoteReference w:id="1"/></w:r>"#,
                Some("note"),
            ),
            (
                r#"<w:fldSimple w:instr="PAGE"><w:r><w:t>1</w:t></w:r></w:fldSimple>"#,
                Some("field"),
            ),
            (
                "<w:sdt><w:sdtContent><w:r><w:t>x</w:t></w:r></w:sdtContent></w:sdt>",
                Some("structured document tag"),
            ),
            ("<w14:foo/>", None),
            (
                r#"<w:r><w:tab/><w:sym w:char="F0B7"/></w:r><m:oMath/>"#,
                None,
            ),
        ] {
            let (_x, p) = one(&format!(
                "<w:p><w:r><w:t>a</w:t></w:r>{content}<w:r><w:t>b</w:t></w:r></w:p>"
            ));
            assert_eq!(
                super::blocker(&p.elements()).map(|(label, _)| label),
                want,
                "{content}"
            );
        }
    }
}
