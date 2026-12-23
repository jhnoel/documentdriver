use crate::*;
use gostd::Result;
use ooxml_tree::{Document, Kind, Node};
use std::rc::Rc;

/// What the workspace knows of an element it created.
#[derive(Clone, Debug)]
pub(crate) struct CreatedRec {
    /// The key of the part it was created in.
    pub(crate) part: Rc<str>,
    /// Its position in the creation order.
    pub(crate) seq: usize,
}

impl Workspace {
    /// record notes nodes as created in part, elements only.
    pub(crate) fn record(&self, part: &str, nodes: &[Node]) {
        let k: Rc<str> = plan::part_key(part).into();
        let mut created = self.created.borrow_mut();
        let mut order = self.order.borrow_mut();
        for &n in nodes {
            if n.kind() != Kind::ElementNode {
                continue;
            }
            let was = created.get(&n);
            if was.is_some_and(|c| c.part == k) {
                continue;
            }
            if was.is_some() {
                self.moved.set(true);
            }
            let seq = was.map_or(created.len(), |c| c.seq);
            let part = k.clone();
            created.insert(n, CreatedRec { part, seq });
            order.entry(k.clone()).or_default().push(n);
        }
    }

    /// Created reports whether element n was created by this workspace: n or
    /// one of its ancestors was inserted new by the core. An element that
    /// existed when the plan started reports false even after it was moved,
    /// renamed or had children added. See the type's notes for what the
    /// answer may be used for: write-set verification, id assignment and
    /// removing what this plan made once nothing uses it, never choosing which
    /// revisions to accept.
    pub fn created(&self, n: Node) -> bool {
        let created = self.created.borrow();
        !created.is_empty() && ancestors(n).any(|p| created.contains_key(&p))
    }

    /// Made reports whether element n is one the plan made: it was inserted
    /// new by the core, or lies inside an element that was, and it was not
    /// moved there from the document. Unlike Created, an element of the
    /// input that a verb moved into a new element (Move or a handle move
    /// into a new group, Wrap, the new half of SplitAt) reports false, and
    /// an element the plan made reports true wherever it is moved. Result
    /// builders use it to tell a unit the plan created from one the input
    /// held at the same address.
    pub fn made(&self, n: Node) -> bool {
        let created = self.created.borrow();
        let placed = self.placed.borrow();
        for p in ancestors(n) {
            if created.contains_key(&p) {
                return true;
            }
            if let Some(&made) = placed.get(&p) {
                return made;
            }
        }
        false
    }

    /// notePlaced records, before a verb moves each element of nodes to a
    /// new parent, whether the plan had made it (Made), so that the move
    /// does not change the answer.
    pub(crate) fn note_placed(&self, nodes: &[Node]) {
        for &n in nodes {
            if n.kind() != Kind::ElementNode {
                continue;
            }
            let made = self.made(n);
            self.placed.borrow_mut().insert(n, made);
        }
    }

    /// CreatedIn returns the elements the core created in part that are still
    /// in its tree, outermost only (an element whose ancestor is also listed is
    /// left out), in creation order. Elements created and later removed are
    /// left out.
    pub fn created_in(&self, part: &str) -> Result<Vec<Node>> {
        let doc = self.tree(part)?;
        let k = plan::part_key(part);
        let mut order = self
            .order
            .borrow()
            .get(k.as_str())
            .cloned()
            .unwrap_or_default();
        if self.moved.get() {
            let created = self.created.borrow();
            order.sort_by_key(|n| created[n].seq);
            order.dedup();
        }
        order.retain(|&n| self.created_now(doc, &k, n));
        Ok(order)
    }

    /// createdNow reports whether CreatedIn lists n for the part with key k,
    /// whose tree is doc: it is recorded there, in the tree, and in no
    /// element also created.
    fn created_now(&self, doc: Document, k: &str, n: Node) -> bool {
        let created = self.created.borrow();
        if created.get(&n).is_none_or(|c| *c.part != *k) {
            return false;
        }
        let mut top = n;
        for p in ancestors(n).skip(1) {
            if created.contains_key(&p) {
                return false;
            }
            top = p;
        }
        top == doc.node()
    }

    /// CreatedNew is CreatedIn for a caller that asks after each operation
    /// and keeps what it was given: it returns the elements of CreatedIn that
    /// no earlier call with the same cursor returned, in no order; one that was
    /// recorded in another part in between is new again. Its cost is that of
    /// the elements recorded since and of those it could not return yet, which
    /// a later operation may put in the tree.
    pub fn created_new(&self, part: &str, c: &mut Cursor) -> Result<Vec<Node>> {
        let doc = self.tree(part)?;
        let k = plan::part_key(part);
        if let Some(order) = self.order.borrow().get(k.as_str()) {
            c.open.extend(&order[c.read..]);
            c.read = order.len();
        }
        let mut out = Vec::new();
        c.open.retain(|&n| {
            let now = self.created_now(doc, &k, n);
            if now {
                out.push(n);
            }
            !now
        });
        Ok(out)
    }
}

/// Cursor is how far a caller of CreatedNew has read one part's created
/// elements: how many of those recorded, and which of them were not in the
/// part's tree or lay inside another. The default has read none.
#[derive(Clone, Debug, Default)]
pub struct Cursor {
    read: usize,
    open: Vec<Node>,
}

/// ancestors yields n, its parent, and so on up to the top of its tree.
pub(crate) fn ancestors(n: Node) -> impl Iterator<Item = Node> {
    std::iter::successors(Some(n), |p| p.parent())
}

impl Handle {
    /// Created reports whether element n was created by this plan (see
    /// Workspace.Created).
    pub fn created(&self, n: Node) -> bool {
        self.w.created(n)
    }
}

impl Workspace {
    /// noteCopy records that element c was made from element src and, when
    /// deep and their subtrees have the same elements by name in document
    /// order, each descendant of c from its counterpart in src.
    pub(crate) fn note_copy(&self, c: Node, src: Node, deep: bool) {
        if c.kind() != Kind::ElementNode || src.kind() != Kind::ElementNode {
            return;
        }
        let mut source = self.source.borrow_mut();
        if deep {
            let (a, b) = (elements_of(c), elements_of(src));
            if a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| x.name() == y.name()) {
                source.extend(a.into_iter().zip(b));
                return;
            }
        }
        source.insert(c, src);
    }
}

/// elementsOf returns n and its descendant elements in document order.
pub(crate) fn elements_of(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    n.walk(&mut |e| {
        if e.kind() != Kind::ElementNode {
            return false;
        }
        out.push(e);
        true
    });
    out
}

impl Workspace {
    /// RecordCopy records that element c, built by a format layer from the
    /// bytes of element src (a property snapshot, rebuilt properties), is a
    /// copy of it, and each descendant of c a copy of its counterpart when
    /// the two subtrees have the same elements. Use it only for a true copy:
    /// the gate lets a copy keep its source's faults.
    pub fn record_copy(&self, c: impl Into<Option<Node>>, src: impl Into<Option<Node>>) {
        if let (Some(c), Some(src)) = (c.into(), src.into()) {
            self.note_copy(c, src, true);
        }
    }

    /// RecordCopies records that the element children of parent, built from
    /// the bytes of the elements from in order (properties rebuilt without
    /// some of their children), are copies of them, each with its
    /// descendants. It records nothing when the counts differ.
    pub fn record_copies(&self, parent: Node, from: &[Node]) {
        let kids = parent.elements();
        if kids.len() != from.len() {
            return;
        }
        for (&c, &src) in kids.iter().zip(from) {
            self.note_copy(c, src, true);
        }
    }

    /// SourceOf returns the element n was copied or split from, or nil when n
    /// was not made as a copy (it existed in the input, or was parsed or
    /// placed fresh). The source may itself be a copy; follow the chain to an
    /// element of the input.
    pub fn source_of(&self, n: Node) -> Option<Node> {
        self.source.borrow().get(&n).copied()
    }
}
