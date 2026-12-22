use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::{Document, Node};
use std::borrow::Cow;

gostd::sentinel! {
    /// ErrNotInput is returned when an original is asked of an element that
    /// did not come from the part as the plan opened it (one the plan built,
    /// parsed from a fragment or copied) and replaced none that did.
    pub fn err_not_input = "edit: element is not from the input"
}

impl Workspace {
    /// noteReplaced records that element n took the place of element old.
    pub(crate) fn note_replaced(&self, n: Node, old: Node) {
        self.replaced.borrow_mut().insert(n, old);
    }

    /// inputOf returns the element of the input that n is, or that n
    /// replaced (through any chain of replacements), and nil when there is
    /// none: an element is of the input when it was parsed with doc.
    pub(crate) fn input_of(&self, doc: Document, n: Node) -> Option<Node> {
        let replaced = self.replaced.borrow();
        std::iter::successors(Some(n), |m| replaced.get(m).copied())
            .find(|m| m.span_in(doc).is_some())
    }
}

/// input_bytes returns the bytes input element n had in doc, "" for an
/// element that is not doc's.
pub(crate) fn input_bytes(doc: Document, n: Node) -> &'static str {
    n.span_in(doc)
        .and_then(|(s, e)| doc.original_string().get(s as usize..e as usize))
        .unwrap_or("")
}

impl Handle {
    /// Original returns the bytes element n had in the input, start tag to
    /// end tag, and true: n's own when n is an element of the handle's part
    /// as the plan opened it (whatever the plan changed in it since), else
    /// those of the input element n took the place of through ReplaceWith.
    /// It returns false for an element the plan made that replaced nothing
    /// of the input.
    pub fn original(&self, n: Node) -> Option<&'static str> {
        let doc = self.w.tree(&self.part).ok()?;
        self.w.input_of(doc, n).map(|m| input_bytes(doc, m))
    }

    /// OriginalAttr returns the decoded value attribute qname of element n
    /// had in the input, and false when n is not an element of the input or
    /// its input start tag had no such attribute.
    pub fn original_attr(&self, n: Node, qname: &str) -> Option<Cow<'static, str>> {
        let doc = self.w.tree(&self.part).ok()?;
        n.span_in(doc)?;
        n.original_attr(qname)
    }

    /// RestoreAttr puts attribute qname of element n back as the input wrote
    /// it (tree.Node.RestoreAttr), removing it when the input had none: the
    /// write a format makes when the value asked for reads as the input's.
    /// n must be one of the handle's branch elements or inside its own
    /// content, and an element of the input (ErrNotInput otherwise).
    pub fn restore_attr(&self, n: impl Into<Option<Node>>, qname: &str) -> Result<()> {
        let n = match n.into() {
            Some(n) if self.br.contains(&n) => n,
            n => self.owns(n)?,
        };
        let doc = self.w.tree(&self.part)?;
        if n.span_in(doc).is_none() {
            return Err(wrapf!(err_not_input(), "{}", n.name()));
        }
        n.restore_attr(qname);
        Ok(())
    }

    /// Restore puts the input's bytes back for element n of the handle's own
    /// content (Original): when n is unchanged input it returns n; otherwise
    /// it replaces n (ReplaceWith) with a copy parsed from those bytes, which
    /// is written byte for byte as the input's, records the copy as made from
    /// the input element, and returns it. It fails with ErrNotInput when n
    /// has no original.
    pub fn restore(&self, n: Node) -> Result<Node> {
        let doc = self.w.tree(&self.part)?;
        let Some(m) = self.w.input_of(doc, n) else {
            return Err(wrapf!(err_not_input(), "{}", n.name()));
        };
        if m == n && !n.modified() {
            return Ok(n);
        }
        let Some(parent) = n.parent() else {
            return Err(errorf!("edit: Restore takes an attached element"));
        };
        let nodes =
            match ooxml_tree::parse_fragment(input_bytes(doc, m).as_bytes(), &in_scope(parent)) {
                Ok(nodes) => nodes,
                Err(e) => return Err(errorf!(wrap e; "edit: restoring {}: {e}", n.name())),
            };
        let &[c] = nodes.as_slice() else {
            return Err(errorf!("edit: restored bytes did not parse as one element"));
        };
        self.replace_with(n, c)?;
        self.w.note_copy(c, m, true);
        Ok(c)
    }
}
