use crate::*;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

impl Env {
    /// reusingLinks returns the hyperlink allocator of a paragraph being
    /// replaced, called before its content goes, with p's hyperlink ids
    /// looked up in the relationships of reads' part: a link to a target one of
    /// p's own hyperlinks names takes that hyperlink's relationship, in
    /// document order (Word gives each link its own relationship, so read's
    /// markup sent back keeps every r:id and writes nothing), with the
    /// relationships prefix declared on part when declare is set (never for
    /// a private copy); once those are used up it is next's (the allocator
    /// of the paragraph's part). owns reports whether a target is one of p's
    /// own links not yet used (build.Options.OwnLink).
    pub(crate) fn reusing_links(
        self: &Rc<Self>,
        reads: &PartReads,
        p: Node,
        next: docx_build::LinkFn,
        declare: bool,
    ) -> std::result::Result<(docx_build::LinkFn, docx_build::TextCheckFn), gostd::Error> {
        let by_id = reads.links()?;
        let mut queue: HashMap<String, VecDeque<String>> = HashMap::new();
        p.walk(&mut |n| {
            if docx_model::is_w(n, "hyperlink")
                && let Some(id) = docx_model::attr(n, "id")
                && let Some(target) = by_id.get(&*id)
            {
                queue
                    .entry(target.clone())
                    .or_default()
                    .push_back(id.into_owned());
            }
            true
        });
        let queue = Rc::new(RefCell::new(queue));
        let unused = queue.clone();
        let (env, part) = (self.clone(), reads.part.clone());
        let alloc = move |target: &str| {
            let id = queue
                .borrow_mut()
                .get_mut(target)
                .and_then(VecDeque::pop_front);
            let Some(id) = id else {
                return next(target);
            };
            if declare {
                env.declare_rel_prefix(&part)?;
            }
            Ok(id)
        };
        let owns = move |target: &str| {
            unused
                .borrow()
                .get(target)
                .is_some_and(|ids| !ids.is_empty())
        };
        Ok((Rc::new(alloc), Rc::new(owns)))
    }
}
