use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

/// CommentDelete is comment.delete (docxdriver's comment_delete).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentDelete {
    #[tag(
        json = "at",
        doc = "The comment (comment:N): it goes with every reply in its thread."
    )]
    pub at: CommentAddress,
}

impl Commented for CommentDelete {}

impl Spec for CommentDelete {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opCommentDelete is comment.delete's entry in the operation table.
pub(crate) fn op_comment_delete() -> OpDef {
    OpDef {
        name: "comment.delete".into(),
        new: Some(Rc::new(|| Box::new(CommentDelete::default()))),
        rules: comment_at_rules::<CommentDelete>(r#"{"op":"comment.delete","at":"comment:"}"#),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl CommentDelete {
    /// Run deletes a comment thread (comments.rs delete_comment_typed): the
    /// comment and every reply chained to it, from each comment part that
    /// exists, and their range markers and reference runs from every story
    /// (docxdriver strips the body's only). The runs an earlier comment.add
    /// of the plan split for a comment of the thread are put back as the
    /// input had them when nothing else changed their paragraph (unsplit).
    /// Comments are not tracked, so both change modes write the same.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.existing_comment_parts()?;
        let root = env.comment(&self.at)?;
        let thread = env.work().comment_thread(&root)?;
        let ids: BTreeMap<String, bool> = thread.iter().map(|c| (c.id.clone(), true)).collect();
        for a in env.anchors(&ids)? {
            let h = env.editor(&a.part, a.n);
            for n in anchor_nodes(a.n, &ids) {
                h.remove_node(n)?;
            }
        }
        env.work().remove_comments(&thread)?;
        for c in &thread {
            env.unsplit(&c.id)?;
        }
        Ok(())
    }
}

/// anchorNodes returns the nodes to remove for anchor n of the comments
/// whose ids are listed: n itself, a range marker or a run that holds
/// nothing else than its properties and their references; of a run with
/// other content (text, another comment's reference) the references alone.
fn anchor_nodes(n: Node, ids: &BTreeMap<String, bool>) -> Vec<Node> {
    if !docx_model::is_w(n, "r") {
        return vec![n];
    }
    let mut refs = Vec::new();
    let mut other = false;
    for c in n.elements_seq() {
        if docx_model::is_w(c, "commentReference")
            && ids.contains_key(&*docx_model::attr_or(c, "id"))
        {
            refs.push(c);
        } else if !docx_model::is_w(c, "rPr") {
            other = true;
        }
    }
    if other { refs } else { vec![n] }
}
