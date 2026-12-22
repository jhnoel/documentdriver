use crate::*;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

impl Env {
    /// reusingLinks returns the hyperlink allocator of a paragraph being
    /// replaced, called before its content goes, with p's hyperlink ids
    /// looked up in the relationships of part: a link to a target one of
    /// p's own hyperlinks names takes that hyperlink's relationship, in
    /// document order (Word gives each link its own relationship, so read's
    /// markup sent back keeps every r:id and writes nothing), with the
    /// relationships prefix declared on part when declare is set (never for
    /// a private copy); once those are used up it is next's (the allocator
    /// of the paragraph's part). owns reports whether a target is one of p's
    /// own links not yet used (build.Options.OwnLink).
    pub(crate) fn reusing_links(self: &Rc<Self>, part: &str, p: Node, next: Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>>, declare: bool) -> std::result::Result<(Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>>, Rc<dyn Fn(&str) -> bool>), gostd::Error> {
        let rels = self.work().package().rels(part)?;
        let mut by_id = HashMap::new();
        for rel in rels.all() {
            if ooxml_ctypes::is(&rel.type_, ooxml_ctypes::REL_HYPERLINK) && rel.external() {
                by_id.insert(rel.id, rel.target);
            }
        }
        let mut queue: HashMap<String, VecDeque<String>> = HashMap::new();
        p.walk(&mut |n| {
            if docx_model::is_w(n, "hyperlink")
                && let Some(id) = docx_model::attr(n, "id")
                && let Some(target) = by_id.get(&*id)
            {
                queue.entry(target.clone()).or_default().push_back(id.into_owned());
            }
            true
        });
        let queue = Rc::new(RefCell::new(queue));
        let unused = queue.clone();
        let (env, part) = (self.clone(), part.to_string());
        let alloc = move |target: &str| {
            let id = queue.borrow_mut().get_mut(target).and_then(VecDeque::pop_front);
            let Some(id) = id else {
                return next(target);
            };
            if declare {
                env.declare_rel_prefix(&part)?;
            }
            Ok(id)
        };
        let owns = move |target: &str| unused.borrow().get(target).is_some_and(|ids| !ids.is_empty());
        Ok((Rc::new(alloc), Rc::new(owns)))
    }
}
