use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

/// objects lists the projected objects of a slide by address, and their
/// addresses.
#[derive(Default)]
pub(crate) struct Objects {
    pub(crate) part: String,
    pub(crate) nodes: HashMap<Ref, Node>,
    pub(crate) refs: HashMap<Node, Ref>,
}

/// Held keeps the list hold_objects made until it is dropped.
#[must_use]
pub struct Held(Rc<Workspace>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.held.replace(None);
    }
}

impl Workspace {
    /// listObjects returns the objects of slide part as they are now.
    fn list_objects(&self, part: &str) -> std::result::Result<Rc<Objects>, gostd::Error> {
        let (_, st) = self.sp_tree(part)?;
        let mut l = Objects {
            part: part.to_string(),
            ..Default::default()
        };
        let mut ords: HashMap<String, i64> = HashMap::new();
        walk_projected(st, &mut |e| {
            let id = object_id(e);
            let ord = ords.entry(id.clone()).or_insert(0);
            *ord += 1;
            let ref_ = Ref {
                part: part.to_string(),
                id,
                ord: *ord,
            };
            l.nodes.insert(ref_.clone(), e);
            l.refs.insert(e, ref_);
            true
        });
        Ok(Rc::new(l))
    }

    /// The held list of slide part, or a new one.
    pub(crate) fn objects(&self, part: &str) -> std::result::Result<Rc<Objects>, gostd::Error> {
        match self.held_objects(part) {
            Some(l) => Ok(l),
            None => self.list_objects(part),
        }
    }

    /// The held list, when it is of slide part.
    pub(crate) fn held_objects(&self, part: &str) -> Option<Rc<Objects>> {
        self.held.borrow().clone().filter(|l| l.part == part)
    }

    /// HoldObjects lists the objects of slide part once, for an operation that
    /// looks up many of them: until the returned value is dropped, addresses
    /// on the slide resolve against that list. Drop it before an object is
    /// added, removed, moved or given another id.
    pub fn hold_objects(self: &Rc<Self>, part: &str) -> Held {
        self.held.replace(self.list_objects(part).ok());
        Held(self.clone())
    }
}
