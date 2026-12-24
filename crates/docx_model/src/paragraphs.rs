use crate::*;
use ooxml_tree::Node;

/// View is which text of a paragraph to project, by tracked-changes
/// semantics.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum View {
    /// Current is the text with every change accepted: inserted text shown,
    /// deleted text hidden.
    #[default]
    Current = 0,
    /// Baseline is the text with every change rejected: inserted text
    /// hidden, deleted text shown.
    Baseline = 1,
    /// All shows both (deleted text still occupies its positions).
    All = 2,
}

/// ViewNamed returns the view a command's internal view name selects:
/// "baseline", "all", and anything else (or nothing) is Current.
pub fn view_named(name: &str) -> View {
    match name {
        "baseline" => View::Baseline,
        "all" => View::All,
        _ => View::Current,
    }
}

/// Paragraph is a story paragraph and its 1-based index in its story.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Paragraph {
    pub index: i64,
    pub node: Node,
}

/// BodyMilestones are the body-level elements that can sit between
/// paragraphs and are not blocks themselves.
pub static BODY_MILESTONES: &[&str] = &[
    "bookmarkStart",
    "bookmarkEnd",
    "commentRangeStart",
    "commentRangeEnd",
    "commentReference",
    "permStart",
    "permEnd",
    "proofErr",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
];

/// isMilestone reports whether n is a body milestone element listed in BodyMilestones.
pub(crate) fn is_milestone(n: impl Into<Option<Node>>) -> bool {
    let n = n.into();
    BODY_MILESTONES.iter().any(|l| is_w(n, l))
}

/// meets_table reports whether the first block from n on, n itself or what
/// step leads to over markers, is a table. Word shows two tables with no
/// paragraph between them as one.
pub fn meets_table(n: Option<Node>, step: fn(Node) -> Option<Node>) -> bool {
    std::iter::successors(n, |&n| step(n))
        .find(|&n| !is_milestone(n))
        .is_some_and(|n| is_w(n, "tbl"))
}

impl XML {
    /// Paragraphs returns every story paragraph of the body, indexed 1-based.
    pub fn paragraphs(&self) -> Vec<Paragraph> {
        self.body().map(paragraphs_in).unwrap_or_default()
    }
}

/// ParagraphsIn returns every story-level w:p under container (a body,
/// header or footer), in document order, indexed 1-based. Paragraphs of a
/// textbox or drawing inside a paragraph belong to another story and are
/// not included; of an mc:AlternateContent only the effective branch is.
pub fn paragraphs_in(container: Node) -> Vec<Paragraph> {
    let mut nodes = Vec::new();
    collect_story_paragraphs(container, &mut nodes);
    nodes
        .into_iter()
        .enumerate()
        .map(|(i, node)| Paragraph {
            index: i as i64 + 1,
            node,
        })
        .collect()
}

/// collectStoryParagraphs recurses only over a tree the tokenizer built, so
/// its depth is bounded by tree.MaxDepth.
pub(crate) fn collect_story_paragraphs(container: Node, out: &mut Vec<Node>) {
    for c in container.children_seq() {
        if !is_element(c) {
            continue;
        }
        if is_local(c, "AlternateContent") {
            if let Some(b) = alternate_content_branch(c) {
                collect_story_paragraphs(b, out);
            }
            continue;
        }
        if is_w(c, "p") {
            out.push(c);
            continue;
        }
        collect_story_paragraphs(c, out);
    }
}

impl XML {
    /// AllParagraphs returns every w:p of the part in document order, nested
    /// ones included.
    pub fn all_paragraphs(&self) -> Vec<Node> {
        let Some(r) = self.root() else {
            return Vec::new();
        };
        descendants(r, &mut |n| is_w(n, "p"))
    }
}

/// AlternateContentBranch returns the effective branch of an
/// mc:AlternateContent: its mc:Fallback. docxdriver advertises none of the
/// extension namespaces a Choice requires, so without a Fallback there is
/// no effective content (nil).
pub fn alternate_content_branch(n: impl Into<Option<Node>>) -> Option<Node> {
    let n = n.into()?;
    if !is_local(n, "AlternateContent") {
        return None;
    }
    child_local(n, "Fallback")
}

/// ParagraphStyle returns the paragraph's w:pPr/w:pStyle/@w:val.
pub fn paragraph_style(p: Node) -> Option<std::borrow::Cow<'static, str>> {
    let ppr = child_w(p, "pPr")?;
    let s = child_w(ppr, "pStyle")?;
    attr(s, "val")
}

/// IsRevIns reports whether n is an insertion wrapper (w:ins or w:moveTo).
pub fn is_rev_ins(n: impl Into<Option<Node>>) -> bool {
    let n = n.into();
    is_w(n, "ins") || is_w(n, "moveTo")
}

/// IsRevDel reports whether n is a deletion wrapper (w:del or w:moveFrom).
pub fn is_rev_del(n: impl Into<Option<Node>>) -> bool {
    let n = n.into();
    is_w(n, "del") || is_w(n, "moveFrom")
}

/// markRPr returns the paragraph mark's run properties, w:pPr/w:rPr, or nil.
pub(crate) fn mark_r_pr(p: Node) -> Option<Node> {
    child_w(child_w(p, "pPr")?, "rPr")
}

/// ParagraphMarkIns returns the paragraph mark's insertion marker
/// (w:pPr/w:rPr/w:ins or w:moveTo), or nil.
pub fn paragraph_mark_ins(p: Node) -> Option<Node> {
    let rpr = mark_r_pr(p)?;
    child_w(rpr, "ins").or_else(|| child_w(rpr, "moveTo"))
}

/// ParagraphMarkDel returns the paragraph mark's deletion marker
/// (w:pPr/w:rPr/w:del or w:moveFrom), or nil.
pub fn paragraph_mark_del(p: Node) -> Option<Node> {
    let rpr = mark_r_pr(p)?;
    child_w(rpr, "del").or_else(|| child_w(rpr, "moveFrom"))
}

/// ParagraphJoinTarget returns the paragraph a removed paragraph mark joins
/// p into: the next block past milestones, when it is a paragraph.
pub fn paragraph_join_target(p: Node) -> Option<Node> {
    let mut cur = p.next_sibling();
    while let Some(n) = cur {
        if is_element(n) && !is_milestone(n) {
            return is_w(n, "p").then_some(n);
        }
        cur = n.next_sibling();
    }
    None
}

/// RejectedInsertionVanishes reports whether rejecting p's inserted mark
/// removes the paragraph outright: nothing joins it, everything in it (and
/// in the run of joined insertions after it) is inserted, and its story
/// stays well formed without it.
pub fn rejected_insertion_vanishes(p: Node) -> bool {
    let mut cur = p;
    loop {
        if paragraph_mark_ins(cur).is_none() || !wholly_inserted(cur) {
            return false;
        }
        let Some(next) = paragraph_join_target(cur) else {
            break;
        };
        cur = next;
    }
    story_survives_without(p) && story_survives_without(cur)
}

/// whollyInserted reports whether every element child of p is pPr or an insertion wrapper.
pub(crate) fn wholly_inserted(p: Node) -> bool {
    p.children_seq()
        .all(|c| !is_element(c) || is_w(c, "pPr") || is_rev_ins(c))
}

/// storySurvivesWithout reports whether the story stays well formed without p.
pub(crate) fn story_survives_without(p: Node) -> bool {
    let Some(parent) = p.parent() else {
        return false;
    };
    let block = |n: Node| is_element(n) && !is_milestone(n);
    let mut cur = p.prev_sibling();
    while let Some(n) = cur {
        if block(n) {
            if is_w(n, "p") {
                return true;
            }
            break;
        }
        cur = n.prev_sibling();
    }
    if is_w(parent, "body") {
        return false;
    }
    let mut cur = p.next_sibling();
    while let Some(n) = cur {
        if block(n) {
            return is_w(n, "p") || is_w(n, "tbl");
        }
        cur = n.next_sibling();
    }
    false
}

/// RowRevision returns a table row's w:trPr/w:ins or w:del marker, or nil.
pub fn row_revision(row: Node) -> Option<Node> {
    let trpr = child_w(row, "trPr")?;
    child_w(trpr, "ins").or_else(|| child_w(trpr, "del"))
}

/// RowRevisions returns a table row's w:trPr/w:ins and w:del markers,
/// the insertion first: a row one author inserted and another deleted has
/// both.
pub fn row_revisions(row: Node) -> impl Iterator<Item = Node> {
    let trpr = child_w(row, "trPr");
    ["ins", "del"]
        .into_iter()
        .filter_map(move |local| child_w(trpr?, local))
}

/// RowGoes reports whether settling removes row: a deleted row on accept,
/// an inserted row on reject.
pub fn row_goes(row: Node, accept: bool) -> bool {
    row_revisions(row).any(|m| is_w(m, "del") == accept)
}

/// ParagraphText returns the paragraph's text in view v: the text read
/// shows, which find searches and select matches (ruling B89). Every
/// element counts as ShownAs says: text and characters as themselves, an
/// object as one ObjectChar; content outside a run (and other content
/// standing where the schema does not allow it) does not count. Nested
/// story paragraphs and paragraph properties contribute nothing; of a
/// paragraph-level mc:AlternateContent only the effective branch does.
pub fn paragraph_text(p: Node, v: View) -> String {
    let mut b = String::new();
    collect_text(p, v, false, false, false, &mut b);
    b
}

/// collectText appends the text of n's children in view v to b: inRun
/// says whether n is a run, inIns and inDel whether n is inside an
/// insertion or a deletion. It recurses only over a tree the tokenizer
/// built.
pub(crate) fn collect_text(
    n: Node,
    v: View,
    in_run: bool,
    in_ins: bool,
    in_del: bool,
    b: &mut String,
) {
    for c in n.children_seq() {
        let s = shown_as(c, in_run);
        match s {
            Shown::ShownRun => collect_text(c, v, true, in_ins, in_del, b),
            Shown::ShownContent => collect_text(
                c,
                v,
                false,
                in_ins || is_rev_ins(c),
                in_del || is_rev_del(c),
                b,
            ),
            Shown::ShownBranch => {
                if let Some(br) = alternate_content_branch(c) {
                    collect_text(br, v, false, in_ins, in_del, b);
                }
            }
            Shown::ShownText | Shown::ShownDeleted | Shown::ShownChar | Shown::ShownObject => {
                if s.in_view(v, in_ins, in_del) {
                    b.push_str(&s.text(c));
                }
            }
            Shown::ShownNot | Shown::ShownStray => {}
        }
    }
}

/// revisionIDTags are the element families carrying a revision w:id; the
/// last four, the move range markers, pair a start and an end under one id.
pub(crate) static REVISION_ID_TAGS: &[&str] = &[
    "ins",
    "del",
    "cellIns",
    "cellDel",
    "cellMerge",
    "moveFrom",
    "moveTo",
    "rPrChange",
    "pPrChange",
    "tblPrChange",
    "trPrChange",
    "tcPrChange",
    "sectPrChange",
    "tblGridChange",
    "numberingChange",
    "tblPrExChange",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
];

pub(crate) const REVISION_RANGE_MARKERS: usize = 16;

/// isRevisionTag reports whether n is a WordprocessingML element named in tags.
pub(crate) fn is_revision_tag(n: impl Into<Option<Node>>, tags: &[&str]) -> bool {
    let n = n.into();
    tags.iter().any(|t| is_w(n, t))
}

impl XML {
    /// RevisionElements returns the revision elements carrying a w:id, except
    /// the move range markers, in document order.
    pub fn revision_elements(&self) -> Vec<Node> {
        let Some(r) = self.root() else {
            return Vec::new();
        };
        descendants(r, &mut |n| {
            is_revision_tag(n, &REVISION_ID_TAGS[..REVISION_RANGE_MARKERS])
                && attr(n, "id").is_some()
        })
    }

    /// MaxRevisionID returns the highest numeric revision id in the part (body,
    /// else the document element), and false when there is none.
    pub fn max_revision_id(&self) -> Option<u64> {
        let scope = self.body().or_else(|| self.root())?;
        let mut best = None;
        scope.walk(&mut |n| {
            if n != scope && is_revision_tag(n, REVISION_ID_TAGS) {
                let id = attr(n, "id").and_then(|v| gostd::strconv::parse_uint(&v, 10, 64).ok());
                best = best.max(id);
            }
            true
        });
        best
    }
}

#[cfg(test)]
mod tests {
    use crate::*;
    use std::rc::Rc;

    fn parse_body(body: &str) -> Rc<XML> {
        parse_xml(format!(r#"<w:document xmlns:w="{NSW}" xmlns:mc="{NSMC}"><w:body>{body}</w:body></w:document>"#).as_bytes()).unwrap()
    }

    #[test]
    fn story_paragraphs() {
        let x = parse_body(concat!(
            r#"<w:p><w:r><w:t>outer</w:t><w:drawing><w:txbxContent><w:p><w:r><w:t>textbox</w:t></w:r></w:p></w:txbxContent></w:drawing></w:r></w:p>"#,
            r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>table</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
            r#"<mc:AlternateContent><mc:Choice Requires="wps"><w:p><w:r><w:t>choice</w:t></w:r></w:p></mc:Choice>"#,
            r#"<mc:Fallback><w:p><w:r><w:t>fallback</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent>"#,
            r#"<w:p><w:r><w:t>last</w:t></w:r></w:p>"#
        ));
        let got: Vec<_> = x
            .paragraphs()
            .iter()
            .map(|p| (p.index, paragraph_text(p.node, View::Current)))
            .collect();
        let want = [
            (1, "outer\u{fffc}"),
            (2, "table"),
            (3, "fallback"),
            (4, "last"),
        ];
        assert_eq!(got, want.map(|(i, t)| (i, t.to_string())));
    }

    #[test]
    fn text_views() {
        let x = parse_body(concat!(
            r#"<w:p><w:r><w:t>keep </w:t></w:r><w:ins w:id="1"><w:r><w:t>new </w:t></w:r></w:ins>"#,
            r#"<w:del w:id="2"><w:r><w:delText>old </w:delText></w:r></w:del><w:moveTo w:id="3"><w:r><w:t>to </w:t></w:r></w:moveTo>"#,
            r#"<w:moveFrom w:id="4"><w:r><w:t>from</w:t></w:r></w:moveFrom></w:p>"#
        ));
        let p = x.paragraphs()[0].node;
        assert_eq!(paragraph_text(p, View::Current), "keep new to ");
        assert_eq!(paragraph_text(p, View::Baseline), "keep old from");
        assert_eq!(paragraph_text(p, View::All), "keep new old to from");
        assert_eq!(x.max_revision_id(), Some(4));
        assert_eq!(x.revision_elements().len(), 4);
    }
}
