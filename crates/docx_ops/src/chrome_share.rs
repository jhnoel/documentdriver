use crate::*;
use docx_model as model;
use ooxml_tree::Node;
use std::collections::HashSet;
use std::rc::Rc;

// A header or footer part may be named by several references: two
// sections that show the same footer (section.set_boundary splits a
// section so), or two kinds of one section. header.set, footer.set and
// their delete operations name one section's story, so before one
// changes such a part the section gets a copy of its own
// (docxedit.CopyStory), and the others keep what they show. A section
// without a reference is another matter: it inherits the previous
// section's story, and follows it.

impl Env {
    /// sharedStory reports whether another header or footer reference of the
    /// document than ref names part.
    pub(crate) fn shared_story(&self, ref_: Node, part: &str) -> gostd::Result<bool> {
        let ws = self.work();
        let rels = ws.package().rels(ws.document_part())?;
        let key = opc::part_key(part);
        let ids: HashSet<String> = rels
            .all()
            .iter()
            .filter(|r| {
                !r.external() && rels.target_part(r).is_ok_and(|n| opc::part_key(&n) == key)
            })
            .map(|r| r.id.to_string())
            .collect();
        let (_, x) = self.main()?;
        let stories = [header_story().ref_, footer_story().ref_];
        Ok(docx_view::sect_pr_nodes(&x).into_iter().any(|s| {
            s.elements_seq().any(|e| {
                e != ref_
                    && stories.iter().any(|r| model::is_w(e, r))
                    && ids.contains(&*model::attr_or(e, "id"))
            })
        }))
    }

    /// onOwnStory runs edit, an operation on section sect's story of c, once
    /// reference ref names a copy of part that no other section shows.
    pub(crate) fn on_own_story(
        &self,
        c: &Chrome,
        sect: Node,
        ref_: Node,
        part: &str,
        edit: impl FnOnce() -> gostd::Result<()>,
    ) -> gostd::Result<()> {
        let h = self.section_handle(sect)?;
        let own = self
            .work()
            .copy_story(&h, ref_, part, c.word, c.rel, c.ct)
            .map_err(|err| match err.is(&docx_edit::err_story_copy_limit()) {
                true => reject(
                    "operation_failed",
                    "at",
                    format!(
                        "the copies of headers and footers that sections share would take more than {} MB of memory: split the plan into several",
                        docx_edit::STORY_COPY_LIMIT >> 20
                    ),
                ),
                false => err,
            })?;
        edit()?;
        self.work().renew(&own, self.index)
    }

    /// storyDeleted reports whether a tracked deletion of the content of
    /// story root records nothing, the story being empty or deleted already:
    /// it makes the deletion on a private copy (core.Private).
    pub(crate) fn story_deleted(self: &Rc<Self>, root: Node) -> bool {
        let orig = root.bytes();
        let Some(copy) = ooxml_tree::parse(&orig).ok().and_then(|doc| doc.root()) else {
            return false;
        };
        let private = Env {
            rev: Some(docx_revise::new(
                &self.author,
                self.now,
                docx_revise::Mode::Track,
            )),
            ..(**self).clone()
        };
        let h = ooxml_edit::private(&docx_edit::format(), copy);
        private.track_story(&h, &copy.elements(), &[], None).is_ok() && copy.bytes() == orig
    }
}
