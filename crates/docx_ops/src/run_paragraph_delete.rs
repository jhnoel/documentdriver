use crate::*;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// DeleteParagraphs is paragraph.delete (docxdriver's delete_paragraphs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DeleteParagraphs {
    #[tag(
        json = "at",
        doc = "One address or a nonempty list. In a list, $name of a list html stands for all its paragraphs."
    )]
    pub at: ParagraphTargets,
}

impl Spec for DeleteParagraphs {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opParagraphDelete is paragraph.delete's entry in the operation table.
pub(crate) fn op_paragraph_delete() -> OpDef {
    OpDef {
        name: "paragraph.delete".into(),
        new: Some(Rc::new(|| Box::new(DeleteParagraphs::default()))),
        ..Default::default()
    }
}

/// top_level reports whether p is a paragraph of the story root itself or of
/// a table cell in it: not inside a text box, a content control or an
/// embedded object.
pub(crate) fn top_level(p: Node, root: Node) -> bool {
    let mut c = p.parent();
    while let Some(e) = c {
        if e == root {
            return true;
        }
        if ["txbxContent", "sdt", "drawing", "object"]
            .iter()
            .any(|l| docx_model::is_w(e, l))
        {
            return false;
        }
        c = e.parent();
    }
    false
}

/// keeps_paragraph reports whether cell keeps a paragraph once those of
/// chosen are deleted and every deletion is accepted. Paragraphs whose marks
/// are deleted already are one with the paragraph they join.
fn keeps_paragraph(cell: Node, chosen: &HashSet<Node>) -> bool {
    let (mut content, mut target) = (false, false);
    for p in cell.elements_seq().filter(|n| docx_model::is_w(*n, "p")) {
        if chosen.contains(&p) {
            target = true;
        } else {
            content |= docx_edit::has_content(p);
        }
        if docx_model::paragraph_mark_del(p).is_none() {
            if content || !target {
                return true;
            }
            (content, target) = (false, false);
        }
    }
    false
}

impl DeleteParagraphs {
    /// Run deletes the paragraphs (typed.rs delete_paragraphs_typed): targets
    /// resolve against the document as earlier operations left it, then go in
    /// document order without repeats, story by story (the body first, then
    /// headers and footers by part name). The revision core does the deletion
    /// (revise.Reviser.DeleteParagraphs); direct mode accepts exactly what it
    /// authored, joining through the workspace. A header's or footer's last
    /// paragraph keeps its mark, as the body's does: the story is left with
    /// an empty paragraph. In direct mode a paragraph wholly made by the plan
    /// is first given back the form track mode gives it (markPlanMade), so it
    /// goes as it does there: removed outright, never taking the previous
    /// paragraph's mark (rulings R2, R9). A last paragraph that takes the
    /// previous paragraph's mark takes its mark run properties too
    /// (adoptMark); joins in every story move the identity by the one rule
    /// (ruling B37).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        /// Target is one paragraph to delete.
        struct Target {
            p: Node,
            id: String,
            /// at[i], the address that named it
            field: String,
        }
        let (main, x) = env.main()?;
        let Some(body) = x.body() else {
            return Err(reject("not_found", "at", "the document has no body"));
        };
        let mut by_part: BTreeMap<String, Vec<Target>> = BTreeMap::new();
        let mut roots: BTreeMap<String, Node> = BTreeMap::from([(main.clone(), body)]);
        for (i, at) in self.at.items.iter().enumerate() {
            let field = self.at.field(i);
            let (part, p, id) = env
                .story_paragraph(at, STORY_CHROME, "paragraph.delete")
                .map_err(|err| amend_rejection(err, |r| r.field = field.clone()))?;
            if part == main {
                if !top_level(p, body) {
                    return Err(reject(
                        "operation_failed",
                        &field,
                        format!(
                            "blocked in paragraph {id}: paragraph.delete takes paragraphs of the body, headers and footers and of their table cells; this one is in a text box, a content control or another embedded object"
                        ),
                    ));
                }
            } else {
                let mut root = p;
                while let Some(up) = root
                    .parent()
                    .filter(|up| up.kind() == ooxml_tree::Kind::ElementNode)
                {
                    root = up;
                }
                if !top_level(p, root) {
                    return Err(reject(
                        "operation_failed",
                        &field,
                        format!(
                            "blocked in paragraph {id}: paragraph.delete takes paragraphs of the body, headers and footers and of their table cells; this one is in a text box, a content control or another embedded object"
                        ),
                    ));
                }
                roots.insert(part.clone(), root);
            }
            by_part
                .entry(part)
                .or_default()
                .push(Target { p, id, field });
        }
        let chosen: HashSet<Node> = by_part.values().flatten().map(|t| t.p).collect();
        let mut cells = HashSet::new();
        for t in by_part.values().flatten() {
            let cell = t.p.parent().filter(|c| docx_model::is_w(*c, "tc"));
            if cell.is_some_and(|c| cells.insert(c) && !keeps_paragraph(c, &chosen)) {
                return Err(reject(
                    "operation_failed",
                    &t.field,
                    format!(
                        "blocked in paragraph {}: a table cell keeps at least one paragraph, and no other is left in this one — paragraph.replace with html \"<p></p>\" empties it",
                        t.id
                    ),
                ));
            }
        }
        // A join in any story moves its identity through the workspace
        // (as env.join does), by the one rule (ruling B37). The reviser
        // keeps the function and env the reviser, so it must not hold env.
        let rev = env.reviser();
        let ws = env.work().clone();
        rev.set_join(Rc::new(move |h, survivor, absorbed, restored| {
            ws.join_paragraphs(h, survivor, absorbed, restored)
                .map(drop)
        }));
        // The body goes first, then the others by part name.
        let body_targets = by_part.remove_entry(&main);
        for (part, mut targets) in body_targets.into_iter().chain(by_part) {
            let root = roots[&part];
            let mut order: HashMap<Node, usize> = HashMap::new();
            if targets.len() == 1 {
                // one target is in order
            } else if part != main {
                root.walk(&mut |n| {
                    if docx_model::is_w(n, "p") {
                        let at = order.len();
                        order.insert(n, at);
                    }
                    true
                });
            } else {
                order.extend(
                    x.all_paragraphs()
                        .into_iter()
                        .enumerate()
                        .map(|(i, p)| (p, i)),
                );
            }
            targets.sort_by_key(|t| order.get(&t.p).copied().unwrap_or(0));
            targets.dedup_by(|a, b| a.p == b.p);
            let h = env.story(&part, root);
            let mut ps = Vec::with_capacity(targets.len());
            for t in &targets {
                ps.push(t.p);
                if rev.mode() == docx_revise::Mode::Direct && plan_made(env.work().core(), t.p) {
                    mark_plan_made(rev, &h, t.p)?;
                }
                if let Err(err) = docx_revise::content_blocker(t.p)
                    && !rev.own_paragraph(t.p)
                {
                    let msg = format!(
                        "blocked in paragraph {}: its content cannot be deleted",
                        t.id
                    );
                    return Err(refuse_at(
                        "operation_failed",
                        &t.field,
                        &msg,
                        deletion_fault(&err),
                    ));
                }
            }
            let d = rev.delete_paragraphs(&h, &ps)?;
            for a in &d.adopted {
                adopt_mark(rev, &h, a.target, a.source)?;
            }
        }
        Ok(())
    }
}

/// markRevisions are the children of a paragraph mark's w:rPr that are
/// not its formatting: the mark's own revision and its property record.
pub(crate) static MARK_REVISIONS: &[&str] = &["ins", "del", "moveFrom", "moveTo", "rPrChange"];

/// markFormatting returns the formatting children of paragraph p's mark
/// run properties (w:pPr/w:rPr), its revisions left out (markRevisions).
pub(crate) fn mark_formatting(p: Node) -> Vec<Node> {
    let Some(rpr) = docx_model::child_w(p, "pPr").and_then(|ppr| docx_model::child_w(ppr, "rPr"))
    else {
        return Vec::new();
    };
    let mut out = rpr.elements();
    out.retain(|c| !MARK_REVISIONS.iter().any(|l| docx_model::is_w(*c, l)));
    out
}

/// adoptMark completes a tail deletion's adoption (revise.Adoption):
/// tail, the deleted last paragraph of its story, took prev's paragraph
/// mark and its paragraph properties (revise.Reviser.AdoptProperties);
/// it takes prev's mark run properties too, its own recorded in a
/// w:rPrChange (ruling B37: what remains has the previous paragraph's
/// content and properties, and P's mark formatting is not swapped for
/// L's). Accepting leaves exactly prev's mark formatting; rejecting
/// restores tail's. Nothing changes when the two are already the same.
pub(crate) fn adopt_mark(
    r: &docx_revise::Reviser,
    h: &Rc<ooxml_edit::Handle>,
    tail: Node,
    prev: Node,
) -> std::result::Result<(), gostd::Error> {
    let (want, have) = (mark_formatting(prev), mark_formatting(tail));
    if want.len() == have.len() && want.iter().zip(&have).all(|(w, c)| w.bytes() == c.bytes()) {
        return Ok(());
    }
    let ppr = h.ensure_in(tail, &docx_edit::w("pPr"))?;
    let rpr = h.ensure_in(ppr, &docx_edit::w("rPr"))?;
    r.property(h, rpr, &mut || {
        for &c in &have {
            h.remove_node(c)?;
        }
        for &c in &want {
            let cp = h.workspace().copy(c)?;
            // A child the schema table does not list (a w14 text effect)
            // follows the ones before it, ahead of the change record.
            match h.place_new(rpr, cp) {
                Err(e) if e.is(&ooxml_edit::err_not_a_child()) => {
                    h.place_unlisted(rpr, cp, &docx_edit::w("rPrChange"))?;
                }
                r => r?,
            }
        }
        Ok(())
    })?;
    Ok(())
}
