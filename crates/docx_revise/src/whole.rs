use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;
use std::rc::Rc;

// Content an operation replaces or deletes whole goes with the tracked
// changes it holds, whoever made them; none is left behind, empty.

/// DELETED are the revisions by which a paragraph mark is pending deletion.
const DELETED: &[&str] = &["del", "moveFrom"];

/// INSERTED are those by which it is pending insertion.
const INSERTED: &[&str] = &["ins", "moveTo"];

/// content_revisions are the tracked changes in the content of paragraph p:
/// insertions, deletions and run formatting changes, not the changes of its
/// mark or properties.
pub fn content_revisions(p: Node) -> Vec<Node> {
    docx_model::descendants(p, &mut |n| {
        let change = docx_model::is_rev_ins(n)
            || docx_model::is_rev_del(n)
            || docx_model::is_w(n, "rPrChange");
        change && ancestor(n, "p") == Some(p) && ancestor(n, "pPr").is_none()
    })
}

/// settle_content settles the tracked changes in paragraph p's content as
/// what read shows of it: inserted content stays, deleted content goes. It
/// reports whether there was one.
pub fn settle_content(
    h: &Rc<ooxml_edit::Handle>,
    p: Node,
) -> std::result::Result<bool, gostd::Error> {
    let found = content_revisions(p);
    let (Some(story), false) = (p.parent(), found.is_empty()) else {
        return Ok(false);
    };
    let picked: HashSet<Node> = found.iter().copied().collect();
    let o = Options {
        accept: true,
        select: Some(Rc::new(move |n| picked.contains(&n))),
        among: Some(found.into()),
        ..Options::default()
    };
    Ok(settle(h, story, &o)? > 0)
}

/// drop_mark_revisions removes the revisions of paragraph p's own mark that
/// kinds names, with the property containers that leaves empty.
fn drop_mark_revisions(
    h: &ooxml_edit::Handle,
    p: Node,
    kinds: &[&str],
) -> std::result::Result<(), gostd::Error> {
    let Some(ppr) = docx_model::child_w(p, "pPr") else {
        return Ok(());
    };
    let Some(rpr) = docx_model::child_w(ppr, "rPr") else {
        return Ok(());
    };
    let marks = rpr.elements_seq().filter(|&n| is_any_w(n, kinds));
    let marks: Vec<Node> = marks.collect();
    if marks.is_empty() {
        return Ok(());
    }
    for m in marks {
        h.remove_node(m).map_err(revise_failed)?;
    }
    for shell in [rpr, ppr] {
        if !shell.has_elements() && !shell.has_attrs() {
            h.remove_node(shell).map_err(revise_failed)?;
        }
    }
    Ok(())
}

impl Reviser {
    /// settle_whole prepares paragraph p, whose content is about to go
    /// whole, in direct mode: the tracked changes of its content are settled,
    /// so nothing of them is left, and so is the pending deletion of its
    /// mark, which the operation decides. Track mode leaves them, as a
    /// deletion is recorded inside or beside them.
    pub(crate) fn settle_whole(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        p: Node,
    ) -> std::result::Result<(), gostd::Error> {
        if self.mode == Mode::Direct {
            settle_content(h, p)?;
            drop_mark_revisions(h, p, DELETED)?;
        }
        Ok(())
    }

    /// settle_mark drops, in direct mode, the pending insertion of the mark
    /// of paragraph p, which stays while the story it is in is replaced.
    pub fn settle_mark(
        &self,
        h: &ooxml_edit::Handle,
        p: Node,
    ) -> std::result::Result<(), gostd::Error> {
        if self.mode == Mode::Direct {
            drop_mark_revisions(h, p, INSERTED)?;
        }
        Ok(())
    }
}
