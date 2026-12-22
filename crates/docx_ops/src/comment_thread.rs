use crate::*;
use docx_model as model;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

impl Env {
    /// existingCommentParts checks, before any change, that every comment
    /// part the document has can be read (unreadable_target otherwise).
    pub(crate) fn existing_comment_parts(&self) -> gostd::Result<()> {
        let cp = self.work().comment_parts()?;
        for name in [&cp.comments, &cp.extended, &cp.ids, &cp.extensible] {
            if name.is_empty() {
                continue;
            }
            let err = match self.work().tree(name) {
                Ok(doc) if doc.root().is_some() => continue,
                Ok(_) => None,
                Err(err) => Some(err),
            };
            return Err(unreadable(
                "",
                "the document's comments cannot be read",
                root_fault(name, err.as_ref(), "root element"),
            ));
        }
        Ok(())
    }

    /// comment resolves a comment address to its record.
    pub(crate) fn comment(&self, at: &CommentAddress) -> gostd::Result<docx_edit::Comment> {
        let id = at.id().unwrap_or_default();
        self.work()
            .comment(&id)?
            .ok_or_else(|| reject("not_found", "at", format!("comment not found: {id}")))
    }
}

/// anchor is one element of a comment's anchor in a story: a range
/// marker (w:commentRangeStart or w:commentRangeEnd) or the run holding
/// its w:commentReference.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Anchor {
    pub(crate) part: String,
    pub(crate) n: Node,
}

impl Env {
    /// anchors returns the anchors of the comments whose ids are listed, in
    /// every story part (the main document, headers, footers, notes),
    /// document order within each.
    pub(crate) fn anchors(&self, ids: &BTreeMap<String, bool>) -> gostd::Result<Vec<Anchor>> {
        let parts = self.work().story_parts()?;
        let cp = self.work().comment_parts()?;
        let listed = |n: Node| ids.get(&*model::attr_or(n, "id")).copied().unwrap_or(false);
        let mut out = Vec::new();
        for part in parts {
            if part == cp.comments {
                continue;
            }
            let Some(root) = self.work().tree(&part).ok().and_then(|doc| doc.root()) else {
                continue; // a story that does not parse holds no anchor we could reach
            };
            root.walk(&mut |n| {
                if (model::is_w(n, "commentRangeStart") || model::is_w(n, "commentRangeEnd"))
                    && listed(n)
                {
                    out.push(Anchor {
                        part: part.clone(),
                        n,
                    });
                } else if model::is_w(n, "r")
                    && n.elements_seq()
                        .any(|c| model::is_w(c, "commentReference") && listed(c))
                {
                    out.push(Anchor {
                        part: part.clone(),
                        n,
                    });
                    return false;
                }
                true
            });
        }
        Ok(out)
    }

    /// editor returns a handle that may change the content of the unit
    /// holding n (its nearest enclosing paragraph, cell, body or part root).
    pub(crate) fn editor(&self, part: &str, n: Node) -> Rc<ooxml_edit::Handle> {
        let mut u = n.parent().unwrap_or(n);
        while let Some(p) = u.parent() {
            if p.kind() == ooxml_tree::Kind::DocumentNode || docx_edit::is_unit(u) {
                break;
            }
            u = p;
        }
        self.work().target(part, "the comment's anchor", u)
    }
}
