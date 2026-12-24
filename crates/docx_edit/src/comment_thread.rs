use crate::*;
use docx_model::{attr_or, is_local};
use gostd::path;
use gostd::strings::{equal_fold, to_upper};
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};

// Comment threads: reading a comment's records, its replies, resolution,
// and removing a thread (comment.reply, comment.set_status,
// comment.delete).

/// Comment is one w:comment record of the comments part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Comment {
    /// ID is its w:id; ParaID the w14:paraId of its last paragraph ("" when
    /// it has none), which its commentsExtended and commentsIds records
    /// name (Word's rule; docxdriver reads the first paragraph's, the same
    /// for the one-paragraph comments it writes).
    pub id: String,
    pub para_id: String,
}

impl Workspace {
    /// Comment returns the comment whose w:id is id, the first such record.
    pub fn comment(&self, id: &str) -> gostd::Result<Option<Comment>> {
        let cp = self.comment_parts()?;
        let recs = self.comment_records(&cp.comments, "comment")?;
        let found = recs.into_iter().find(|&c| attr_or(c, "id") == id);
        Ok(found.map(|c| Comment {
            id: id.into(),
            para_id: last_para_id(c),
        }))
    }

    /// CommentThread returns the comments of the thread rooted at root: root
    /// and every reply whose commentsExtended paraIdParent chains to it
    /// (comments.rs delete_comment_typed), in comments-part order, each once.
    /// Another comment that shares root's paragraph id (a defect of the
    /// input) is no reply to it.
    /// A comment without a paragraph id is a thread of its own (docxdriver
    /// threads every comment without one together, W14).
    pub fn comment_thread(&self, root: &Comment) -> gostd::Result<Vec<Comment>> {
        self.comment_threads(std::slice::from_ref(root))
    }

    /// commentThreads returns the comments of the threads rooted at roots, as
    /// CommentThread does for one, in comments-part order, each once. The
    /// comment parts are read once.
    pub(crate) fn comment_threads(&self, roots: &[Comment]) -> gostd::Result<Vec<Comment>> {
        let cp = self.comment_parts()?;
        // The replies' paragraph ids by the paragraph id they answer.
        let mut answers: HashMap<String, Vec<String>> = HashMap::new();
        for e in self.comment_records(&cp.extended, "commentEx")? {
            let parent = to_upper(&attr_or(e, "paraIdParent"));
            if !parent.is_empty() {
                let reply = to_upper(&attr_or(e, "paraId"));
                answers.entry(parent).or_default().push(reply);
            }
        }
        let root_ids: HashSet<&str> = roots.iter().map(|r| r.id.as_str()).collect();
        // The paragraph ids of replies to a root.
        let mut replies = HashSet::new();
        let mut thread = HashSet::new();
        for root in roots.iter().filter(|r| !r.para_id.is_empty()) {
            let own = to_upper(&root.para_id);
            let mut next = vec![own.clone()];
            while let Some(p) = next.pop() {
                if p != own {
                    replies.insert(p.clone());
                }
                if !thread.contains(&p) {
                    next.extend(answers.get(&p).into_iter().flatten().cloned());
                    thread.insert(p);
                }
            }
        }
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for c in self.comment_records(&cp.comments, "comment")? {
            let id = attr_or(c, "id").into_owned();
            if seen.contains(&id) {
                continue;
            }
            let para_id = last_para_id(c);
            let up = to_upper(&para_id);
            if root_ids.contains(id.as_str()) || !up.is_empty() && replies.contains(&up) {
                seen.insert(id.clone());
                out.push(Comment { id, para_id });
            }
        }
        Ok(out)
    }

    /// commentsByID returns the first comment record of each w:id.
    pub(crate) fn comments_by_id(&self) -> gostd::Result<HashMap<String, Comment>> {
        let cp = self.comment_parts()?;
        let mut out: HashMap<String, Comment> = HashMap::new();
        for c in self.comment_records(&cp.comments, "comment")? {
            let id = attr_or(c, "id").into_owned();
            out.entry(id).or_insert_with_key(|id| Comment {
                id: id.clone(),
                para_id: last_para_id(c),
            });
        }
        Ok(out)
    }

    /// RemoveComments removes the records of comments from each comment part
    /// that exists: every w:comment with one of their ids, the commentEx and
    /// commentId of their paragraph ids, and the commentExtensible of those
    /// commentIds' durable ids. The records of a paragraph id a comment that
    /// stays has too are kept. It declares what it changes.
    pub fn remove_comments(&self, comments: &[Comment]) -> gostd::Result<()> {
        let cp = self.comment_parts()?;
        let ids: HashSet<&str> = comments.iter().map(|c| c.id.as_str()).collect();
        let mut paras: HashSet<String> = comments
            .iter()
            .filter(|c| !c.para_id.is_empty())
            .map(|c| to_upper(&c.para_id))
            .collect();
        for c in self.comment_records(&cp.comments, "comment")? {
            if !ids.contains(&*attr_or(c, "id")) {
                paras.remove(&to_upper(&last_para_id(c)));
            }
        }
        let mut durable = HashSet::new();
        self.drop_records(&cp.comments, &mut |c| {
            is_local(c, "comment") && ids.contains(&*attr_or(c, "id"))
        })?;
        self.drop_records(&cp.extended, &mut |c| {
            is_local(c, "commentEx") && paras.contains(&to_upper(&attr_or(c, "paraId")))
        })?;
        self.drop_records(&cp.ids, &mut |c| {
            let pick = is_local(c, "commentId") && paras.contains(&to_upper(&attr_or(c, "paraId")));
            if pick {
                durable.insert(to_upper(&attr_or(c, "durableId")));
            }
            pick
        })?;
        self.drop_records(&cp.extensible, &mut |c| {
            is_local(c, "commentExtensible")
                && durable.contains(&to_upper(&attr_or(c, "durableId")))
        })
    }

    /// CommentDone reports a comment's resolution as its commentsExtended
    /// record gives it (w15:done="1"), and whether it has one.
    pub fn comment_done(&self, c: &Comment) -> gostd::Result<Option<bool>> {
        let cp = self.comment_parts()?;
        let exs = self.comment_records(&cp.extended, "commentEx")?;
        let found = exs
            .into_iter()
            .find(|&e| !c.para_id.is_empty() && equal_fold(&attr_or(e, "paraId"), &c.para_id));
        Ok(found.map(|e| attr_or(e, "done") == "1"))
    }

    /// SetCommentDone writes a comment's resolution (comments.rs
    /// resolve_comment_typed): w15:done on its commentEx, under whichever name
    /// the attribute already has, or a new commentEx where it has none; and a
    /// commentsExtended part, related and registered, where the document has
    /// none (docxdriver registers the parts and writes none, W1). It declares
    /// what it changes.
    pub fn set_comment_done(&self, c: &Comment, done: bool) -> gostd::Result<()> {
        let mut part = self.comment_parts()?.extended;
        if part.is_empty() {
            part = self.add_comment_part(1)?;
        }
        let part = part.as_str();
        let v = if done { "1" } else { "0" };
        let w15 = w15();
        for e in self.comment_records(part, "commentEx")? {
            if !equal_fold(&attr_or(e, "paraId"), &c.para_id) {
                continue;
            }
            let name = match e
                .attr_names_seq()
                .find(|name| *name == "done" || name.ends_with(":done"))
            {
                Some(name) => name.to_string(),
                None => match e.lookup_namespace(w15.uris[0]) {
                    Some(prefix) if !prefix.is_empty() => format!("{prefix}:done"),
                    _ => gostd::bail!(
                        "edit: the commentEx of comment {} is not in the w15 namespace",
                        c.id
                    ),
                },
            };
            return self.core.part(part)?.set_node_attr(e, &name, v);
        }
        self.comment_root(part, &COMMENT_KINDS[1])?;
        self.core
            .ensure_root_namespace(part, w15.prefix, w15.uris[0], true)?;
        let frag = format!(
            "<w15:commentEx w15:paraId=\"{}\" w15:done=\"{v}\"/>",
            esc(&c.para_id)
        );
        self.append_record(
            part,
            frag.as_bytes(),
            &BTreeMap::from([("w15".into(), w15.uris[0].to_string())]),
        )
    }

    /// addCommentPart adds the empty comment part of kind k (an index of
    /// commentKinds) beside the main document, related and registered, and
    /// returns its name. It refuses up front, adding nothing, when the content
    /// types stream cannot register it or the document relates to one the
    /// package lacks.
    pub(crate) fn add_comment_part(&self, k: usize) -> gostd::Result<String> {
        self.pkg.registers_types()?;
        let kind = &COMMENT_KINDS[k];
        self.missing_part(kind.rel)?;
        let name = path::join(&[&path::dir(&self.doc), kind.file]);
        if self.pkg.has(&name) {
            return Err(unrelated(&name, ooxml_ctypes::last(kind.rel)));
        }
        self.add_sibling(&name, kind.ct, kind.empty, kind.rel)?;
        Ok(name)
    }
}

/// lastParagraph is the last w:p of comment record c, or nil.
pub(crate) fn last_paragraph(c: Node) -> Option<Node> {
    let mut last = None;
    c.walk(&mut |n| {
        if is_local(n, "p") {
            last = Some(n);
        }
        true
    });
    last
}

/// lastParaID is the w14:paraId of comment record c's last paragraph, or
/// "".
pub(crate) fn last_para_id(c: Node) -> String {
    last_paragraph(c).map_or_else(String::new, |p| attr_or(p, "paraId").into_owned())
}

impl Workspace {
    /// EnsureCommentParaID gives comment c's last paragraph a fresh w14:paraId
    /// (CommentParaID) when it has none, so that its commentsExtended and
    /// commentsIds records can name it, and returns the comment with it. A
    /// comment without a paragraph is returned as it is. It declares what it
    /// changes.
    pub fn ensure_comment_para_id(&self, c: &Comment) -> gostd::Result<Comment> {
        if !c.para_id.is_empty() {
            return Ok(c.clone());
        }
        let part = &self.comment_parts()?.comments;
        let rec = self
            .comment_records(part, "comment")?
            .into_iter()
            .find(|&r| attr_or(r, "id") == c.id);
        let Some(p) = rec.and_then(last_paragraph) else {
            return Ok(c.clone());
        };
        let id = self.comment_para_id()?;
        let w14 = w14();
        self.core
            .ensure_root_namespace(part, w14.prefix, w14.uris[0], true)?;
        let h = self.core.part(part)?;
        let prefix = p.lookup_namespace(w14.uris[0]).unwrap_or("");
        if prefix.is_empty() {
            gostd::bail!(
                "edit: the w14 namespace is not in scope in comment {}",
                c.id
            );
        }
        h.set_node_attr(p, &format!("{prefix}:paraId"), &id)?;
        Ok(Comment {
            id: c.id.clone(),
            para_id: id,
        })
    }
}
