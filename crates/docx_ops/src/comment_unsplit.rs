use crate::*;
use docx_model as model;
use ooxml_tree::Document;
use ooxml_tree::Node;

impl Env {
    /// inputUnchanged reports whether paragraph p is an element of part as
    /// the plan opened it that no operation has changed yet: the only kind
    /// of paragraph whose input bytes a later restore can put back.
    pub(crate) fn input_unchanged(&self, part: &str, p: Node) -> gostd::Result<bool> {
        let doc = self.work().tree(part)?;
        Ok(p.span_in(doc).is_some() && !p.modified())
    }

    /// unsplit puts back the input's runs of the paragraphs an earlier
    /// comment.add of the plan split for comment id, each on its own (rulings R2: a comment
    /// added and deleted again writes nothing). It acts only when the
    /// paragraph, its markers gone, is exactly as the split left it, so that
    /// the split is the only change in it: each child the split made goes,
    /// and each input child it changed is restored to the input's bytes
    /// (core.Handle.Restore). A paragraph changed since, or a child holding a
    /// paragraph or table (a text box, whose paragraphs other operations
    /// address by node), is left as it is.
    pub(crate) fn unsplit(&self, id: &str) -> gostd::Result<()> {
        let ws = self.work();
        for s in ws.take_comment_splits(id) {
            self.unsplit_paragraph(s)?;
        }
        Ok(())
    }

    /// unsplit_paragraph is unsplit for the paragraph of split s.
    fn unsplit_paragraph(&self, s: docx_edit::CommentSplit) -> gostd::Result<()> {
        let ws = self.work();
        let (main, _) = self.main()?;
        let doc = ws.tree(&main)?;
        let p = s.para;
        if !attached_to(doc, p) || gostd::unicode::utf8::lossy(&p.bytes()) != s.split {
            return Ok(());
        }
        let (mut drop, mut restore) = (Vec::new(), Vec::new());
        for c in p.elements_seq() {
            if ws.core().created(c) {
                drop.push(c);
            } else if c.modified() {
                restore.push(c);
            } else {
                continue;
            }
            if holds_block(c) {
                return Ok(());
            }
        }
        let h = ws.target(&main, "the comment's paragraph", p);
        for c in drop {
            h.remove_node(c)?;
        }
        for c in restore {
            h.restore(c)?;
        }
        Ok(())
    }
}

/// attachedTo reports whether n is in doc's tree.
pub(crate) fn attached_to(doc: Document, n: Node) -> bool {
    let mut n = Some(n);
    while let Some(e) = n {
        if e == doc.node() {
            return true;
        }
        n = e.parent();
    }
    false
}

/// holdsBlock reports whether element n holds a paragraph or a table.
pub(crate) fn holds_block(n: Node) -> bool {
    let mut found = false;
    n.walk(&mut |e| {
        found = found || model::is_w(e, "p") || model::is_w(e, "tbl");
        !found
    });
    found
}
