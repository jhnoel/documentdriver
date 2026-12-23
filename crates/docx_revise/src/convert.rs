use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Converted is what Convert did, by revision kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Converted {
    /// IDs are the w:id of every revision converted, in the order
    /// converted.
    pub ids: Vec<String>,
    pub inserted: i64,
    pub deleted: i64,
    pub marks: i64,
    pub rows: i64,
    pub formatting: i64,
}

impl Converted {
    /// Count is how many revisions were converted.
    pub fn count(&self) -> i64 {
        self.ids.len() as i64
    }
}

/// convEntry is one revision Convert may convert (revisions.rs
/// RevisionEntry).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ConvEntry {
    pub(crate) node: Node,
    pub(crate) para: Node,
    pub(crate) mark: bool,
    pub(crate) row: bool,
    /// a content wrapper; an insertion (w:ins, w:moveTo)
    pub(crate) content: bool,
    pub(crate) ins: bool,
}

/// ConvertOptions say what Convert converts.
#[derive(Clone, Default)]
pub struct ConvertOptions {
    /// Select picks the revisions (nil: all).
    pub select: Option<Rc<dyn Fn(Node) -> bool>>,
    /// Paragraphs, when set, limits Convert to the revisions of these
    /// paragraphs (and of the rows holding one); records outside
    /// paragraphs (table, row, cell and section properties) are then left.
    pub paragraphs: Option<HashMap<Node, bool>>,
}

/// Convert settles the selected revisions under scope into amendment
/// formatting (revisions.rs convert_in, 37 CFR 1.121): inserted text
/// stays, underlined; deleted text comes back, struck through; text
/// deleted inside a converted insertion goes (it was never in the
/// source); paragraph marks and table rows stay, unmarked; property
/// changes are accepted. It writes no revision. Every change goes through
/// h, a region over scope.
pub fn convert(
    h: &Rc<ooxml_edit::Handle>,
    scope: impl Into<Option<Node>>,
    o: &ConvertOptions,
) -> std::result::Result<Converted, gostd::Error> {
    let mut done = Converted::default();
    let Some(scope) = scope.into() else {
        return Ok(done);
    };
    let mut s = Settler::new(
        h,
        scope,
        &Options {
            accept: true,
            select: o.select.clone(),
            ..Options::default()
        },
    );
    let in_scope = |e: &ConvEntry| {
        let Some(paragraphs) = &o.paragraphs else {
            return true;
        };
        let chosen = |n: Node| paragraphs.get(&n) == Some(&true);
        if e.row {
            first_descendant(e.para, &mut |n| chosen(n)).is_some()
        } else {
            // A text box's paragraph is also of the paragraphs holding the box.
            std::iter::successors(Some(e.para), |a| a.parent()).any(chosen)
        }
    };
    let mut entries: Vec<ConvEntry> = Vec::new();
    let mut add = |e: ConvEntry| {
        if s.picked(e.node) && in_scope(&e) {
            entries.push(e);
        }
    };
    // Stored copies are converted too, but for the unedited.
    let boxes = docx_model::TextBoxes::default();
    for p in every_paragraph(scope) {
        let entry = |node| ConvEntry {
            node,
            para: p,
            mark: false,
            row: false,
            content: false,
            ins: false,
        };
        for w in content_wrappers(p, &boxes) {
            add(ConvEntry {
                content: true,
                ins: docx_model::is_rev_ins(w),
                ..entry(w)
            });
        }
        for m in [
            docx_model::paragraph_mark_ins(p),
            docx_model::paragraph_mark_del(p),
        ]
        .into_iter()
        .flatten()
        {
            add(ConvEntry {
                mark: true,
                ..entry(m)
            });
        }
        for r in own(p, &boxes, &mut is_record) {
            add(entry(r));
        }
        if let Some(m) = numbering_mark(p) {
            add(entry(m));
        }
    }
    for row in docx_model::descendants(scope, &mut |n| docx_model::is_w(n, "tr")) {
        for m in docx_model::row_revisions(row) {
            add(ConvEntry {
                node: m,
                para: row,
                mark: false,
                row: true,
                content: false,
                ins: false,
            });
        }
    }
    let chosen: HashSet<Node> = entries.iter().map(|e| e.node).collect();
    // Deletions inside an insertion converted here.
    let doubly_new: HashSet<Node> = entries
        .iter()
        .filter(|e| e.content && !e.ins)
        .map(|e| e.node)
        .filter(|&n| {
            ancestor_where(n, &mut |a| docx_model::is_rev_ins(a) && chosen.contains(&a)).is_some()
        })
        .collect();
    let gaps = replacement_gaps(&entries, &doubly_new);
    let note =
        |n: Node, done: &mut Converted| done.ids.extend(docx_model::attr(n, "id").map(Into::into));
    let note_move = |n: Node, s: &mut Settler| {
        if docx_model::is_local(n, "moveTo") || docx_model::is_local(n, "moveFrom") {
            s.moves.insert(docx_model::attr_or(n, "id").into());
        }
    };
    for e in entries.iter().filter(|e| e.content && e.ins) {
        note(e.node, &mut done);
        note_move(e.node, &mut s);
        format_runs(h, e.node, "u")?;
        wrap(h.unwrap(e.node))?;
        done.inserted += 1;
    }
    for e in entries.iter().filter(|e| e.content && !e.ins) {
        note(e.node, &mut done);
        note_move(e.node, &mut s);
        if root_of(e.node).is_none() {
            // Gone with the deletion around it.
        } else if doubly_new.contains(&e.node) {
            s.remove_content(e.node)?;
        } else {
            for c in e.node.elements() {
                wrap(mark_leaves(h, c, false))?;
            }
            format_runs(h, e.node, "strike")?;
            wrap(h.unwrap(e.node))?;
        }
        done.deleted += 1;
    }
    for e in entries.iter().filter(|e| e.mark) {
        note(e.node, &mut done);
        s.remove(e.node)?;
        done.marks += 1;
    }
    for e in entries.iter().filter(|e| e.row) {
        note(e.node, &mut done);
        let trpr = e.node.parent();
        s.remove(e.node)?;
        if let Some(trpr) = trpr.filter(|t| !t.has_elements() && !t.has_attrs()) {
            s.remove(trpr)?;
        }
        done.rows += 1;
    }
    for e in &entries {
        if e.content || e.mark || e.row || root_of(e.node).is_none() {
            continue;
        }
        note(e.node, &mut done);
        s.remove(e.node)?;
        done.formatting += 1;
    }
    // Table, row, cell and section records are not paragraph-anchored.
    if o.paragraphs.is_none() {
        // One scan: accepting a record removes it with its snapshot,
        // which never brings another into view.
        let records = docx_model::descendants(scope, &mut |n| {
            (settled_snapshot(n).is_some() || is_cell_mark(n)) && s.picked(n)
        });
        for r in records {
            if root_of(r).is_none() {
                continue; // inside a record removed before it
            }
            note(r, &mut done);
            // A cell insertion or deletion keeps its cell, like a row; a
            // tracked merge or split is accepted.
            if docx_model::is_w(r, "cellMerge") {
                s.resolve_merge(r)?;
            } else {
                s.remove(r)?;
            }
            done.formatting += 1;
        }
    }
    for [left, right] in gaps {
        plain_space(h, left, right)?;
    }
    if !s.moves.is_empty() {
        s.sel = Some(Rc::new(|_| true));
        s.move_markers(scope)?;
    }
    Ok(done)
}

/// wrapperText is the text of n's live and deleted text leaves, and its
/// runs, without what is in the elements removed.
pub(crate) fn wrapper_text(n: Node, removed: &HashSet<Node>) -> (Vec<char>, Vec<Node>) {
    let (mut text, mut runs) = (Vec::new(), Vec::new());
    n.walk(&mut |d| {
        if removed.contains(&d) {
            return false;
        }
        if docx_model::is_w(d, "t") || docx_model::is_w(d, "delText") {
            text.extend(d.text().chars());
        }
        if docx_model::is_w(d, "r") {
            runs.push(d);
        }
        true
    });
    (text, runs)
}

/// replacementGaps are the places where a converted deletion and a
/// converted insertion meet with a word character on both sides
/// (revisions.rs replacement_gaps): the redline of a replaced word shares
/// one surrounding space between them, so converted they would run
/// together. Each is the last run of the first and the first run of the
/// second; a plain space goes between them. What is in the elements
/// removed is not converted but goes, so it counts for neither.
pub(crate) fn replacement_gaps(entries: &[ConvEntry], removed: &HashSet<Node>) -> Vec<[Node; 2]> {
    let order: Vec<Node> = entries
        .iter()
        .filter(|e| e.content && !removed.contains(&e.node))
        .map(|e| e.node)
        .collect();
    let content: HashSet<Node> = order.iter().copied().collect();
    let word = |c: Option<&char>| {
        c.is_some_and(|&c| gostd::unicode::is_letter(c) || gostd::unicode::is_number(c))
    };
    let mut gaps = Vec::new();
    for left in order {
        let Some(right) = docx_model::next_element(left).filter(|r| content.contains(r)) else {
            continue;
        };
        if docx_model::is_rev_ins(left) == docx_model::is_rev_ins(right) {
            continue;
        }
        let (left_text, left_runs) = wrapper_text(left, removed);
        let (right_text, right_runs) = wrapper_text(right, removed);
        if !word(left_text.last()) || !word(right_text.first()) {
            continue;
        }
        if let (Some(&l), Some(&r)) = (left_runs.last(), right_runs.first()) {
            gaps.push([l, r]);
        }
    }
    gaps
}

/// plainSpace puts one plain space run before right: left's run
/// properties without the underline or strike conversion gave it
/// (revisions.rs insert_plain_space).
pub(crate) fn plain_space(
    h: &ooxml_edit::Handle,
    left: Node,
    right: Node,
) -> std::result::Result<(), gostd::Error> {
    let Some(parent) = right.parent() else {
        return Ok(());
    };
    let mut frag = b"<w:r>".to_vec();
    if let Some(rpr) = docx_model::child_w(left, "rPr") {
        let kept = base_bytes(rpr, &["u", "strike", "dstrike", "rPrChange"]);
        if !kept.is_empty() {
            frag.extend_from_slice(b"<w:rPr>");
            frag.extend_from_slice(&kept);
            frag.extend_from_slice(b"</w:rPr>");
        }
    }
    frag.extend_from_slice(b"<w:t xml:space=\"preserve\"> </w:t></w:r>");
    let nodes = wrap(h.workspace().parse(parent, &frag, &word_ns()))?;
    wrap(h.place_at(parent, nodes[0], right))
}

/// formatRuns underlines (property "u") or strikes ("strike") every run
/// in wrapper whose nearest revision wrapper it is, keeping an underline
/// or strike the run already has (revisions.rs format_runs).
pub(crate) fn format_runs(
    h: &ooxml_edit::Handle,
    wrapper: Node,
    property: &str,
) -> std::result::Result<(), gostd::Error> {
    let runs = docx_model::descendants(wrapper, &mut |n| {
        docx_model::is_w(n, "r")
            && ancestor_where(n, &mut |a| {
                a == wrapper || docx_model::is_rev_ins(a) || docx_model::is_rev_del(a)
            }) == Some(wrapper)
    });
    // Whether rpr's toggle or underline child local is on.
    let on = |rpr: Node, local: &str| {
        docx_model::child_w(rpr, local).is_some_and(|n| {
            !["0", "false", "off", "none"].contains(&docx_model::attr_or(n, "val").as_ref())
        })
    };
    for run in runs {
        let rpr = wrap(h.ensure_in(run, &docx_edit::w("rPr")))?;
        if property == "strike" {
            if on(rpr, "strike") || on(rpr, "dstrike") {
                continue;
            }
            let n = wrap(h.ensure_in(rpr, &docx_edit::w("strike")))?;
            for a in n.attrs() {
                if a.name == "val" || a.name == w_name(n, "val") {
                    wrap(h.remove_node_attr(n, a.name))?;
                }
            }
            continue;
        }
        if on(rpr, "u") {
            continue;
        }
        let n = wrap(h.ensure_in(rpr, &docx_edit::w("u")))?;
        wrap(h.set_node_attr(n, &w_name(n, "val"), "single"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reviser::tests::{body_of, parse, private};

    // A deletion inside another one, both in a converted insertion, goes
    // with the outer one and counts as converted.
    #[test]
    fn nested_deletion_goes_with_the_outer_one() {
        let x = parse(
            r#"<w:p><w:ins w:id="1"><w:r><w:t>i</w:t></w:r><w:del w:id="2"><w:r><w:delText>a</w:delText></w:r><w:del w:id="3"><w:r><w:delText>b</w:delText></w:r></w:del></w:del></w:ins></w:p>"#,
        );
        let done = convert(&private(&x), scope(&x), &ConvertOptions::default()).unwrap();
        assert_eq!((done.inserted, done.deleted), (1, 2));
        assert_eq!(done.ids, ["1", "2", "3"]);
        assert_eq!(
            body_of(&x),
            r#"<w:p><w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>i</w:t></w:r></w:p>"#
        );
    }

    // A deletion beside an insertion whose text at that side was deleted
    // again takes a space only for the text that stays.
    #[test]
    fn no_gap_beside_removed_text() {
        let old = r#"<w:del w:id="1"><w:r><w:delText>old</w:delText></w:r></w:del>"#;
        let gone = r#"<w:del w:id="3"><w:r><w:delText>gone</w:delText></w:r></w:del>"#;
        let struck = "<w:r><w:rPr><w:strike/></w:rPr><w:t>old</w:t></w:r>";
        let space = r#"<w:r><w:t xml:space="preserve"> </w:t></w:r>"#;
        let added = r#"<w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>new</w:t></w:r>"#;
        for (ins, want) in [
            (gone.to_string(), struck.to_string()),
            (
                format!("{gone}<w:r><w:t>new</w:t></w:r>"),
                format!("{struck}{space}{added}"),
            ),
        ] {
            let x = parse(&format!(r#"<w:p>{old}<w:ins w:id="2">{ins}</w:ins></w:p>"#));
            convert(&private(&x), scope(&x), &ConvertOptions::default()).unwrap();
            assert_eq!(body_of(&x), format!("<w:p>{want}</w:p>"));
        }
    }
}
