use docx_model as model;
use ooxml_tree::Node;
use std::rc::Rc;

/// planMade reports whether paragraph p is wholly this plan's own: made
/// new by an earlier operation (not a copy or split of an element the
/// input held), its mark unrevised, and its content only plain runs
/// (properties, text, tabs and breaks). In track mode such a paragraph is
/// the author's pending insertion (revise.Reviser.OwnParagraph); in
/// direct mode the operation that made it has accepted it already.
pub(crate) fn plan_made(ws: &ooxml_edit::Workspace, p: Node) -> bool {
    if !ws.created(p)
        || ws.source_of(p).is_some()
        || model::paragraph_mark_ins(p).is_some()
        || model::paragraph_mark_del(p).is_some()
    {
        return false;
    }
    p.elements_seq()
        .filter(|c| !model::is_w(*c, "pPr"))
        .all(|c| {
            model::is_w(c, "r")
                && c.elements_seq().all(|leaf| {
                    ["rPr", "t", "tab", "br"]
                        .iter()
                        .any(|l| model::is_w(leaf, l))
                })
        })
}

/// markPlanMade gives paragraph p, which planMade reports wholly the
/// plan's own, back the form track mode gives it: its mark and its runs
/// the author's pending insertion. The revision core then deletes it as
/// track mode does (removed outright, the previous paragraph untouched;
/// rulings R2 and R9): direct mode accepted the insertion when the
/// operation that made it ended, and deleting the accepted paragraph
/// would take the previous paragraph's mark instead, rewriting that
/// paragraph's identity, attributes and mark. The marks go with the
/// paragraph; where the core keeps the paragraph, Finish accepts them.
pub(crate) fn mark_plan_made(
    r: &docx_revise::Reviser,
    h: &Rc<ooxml_edit::Handle>,
    p: Node,
) -> gostd::Result<()> {
    r.mark_paragraph(h, p, "ins")?;
    let runs: Vec<Node> = p.elements_seq().filter(|c| model::is_w(*c, "r")).collect();
    if !runs.is_empty() {
        r.insert(h, &runs)?;
    }
    Ok(())
}
