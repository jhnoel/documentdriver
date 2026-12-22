use crate::*;
use std::rc::Rc;

/// The nodes of a parse in the order they were made, a parent before its
/// children. The builder names a node by its index here, so it can add to
/// any open element; `finish` then builds the shared tree.
#[derive(Default)]
pub(crate) struct Slab {
    slots: Vec<Slot>,
}

/// A node being built: its children are attached by `Slab::finish`.
struct Slot {
    node: Node,
    parent: Option<usize>,
    last_kid: Option<usize>,
    kids: usize,
}

impl Slab {
    /// Adds a node that has no parent yet and returns its index.
    pub(crate) fn node(&mut self, node: Node) -> usize {
        self.slots.push(Slot { node, parent: None, last_kid: None, kids: 0 });
        self.slots.len() - 1
    }

    /// Returns the node at `i`.
    pub(crate) fn get(&self, i: usize) -> &Node {
        &self.slots[i].node
    }

    /// Returns the node at `i` for a change.
    pub(crate) fn get_mut(&mut self, i: usize) -> &mut Node {
        &mut self.slots[i].node
    }

    /// Appends the node `k`, made after `p`, to the children of `p`.
    pub(crate) fn append_kid(&mut self, p: usize, k: usize) {
        self.slots[k].parent = Some(p);
        self.slots[p].last_kid = Some(k);
        self.slots[p].kids += 1;
    }

    /// Adds text to `n`, merging it into a trailing text node.
    pub(crate) fn append_text(&mut self, n: usize, s: &str, off: i64) {
        if let Some(k) = self.slots[n].last_kid
            && self.slots[k].node.tag.is_empty()
        {
            self.slots[k].node.text.push_str(s);
            return;
        }
        let k = self.node(Node { text: s.to_string(), off, ..Node::default() });
        self.append_kid(n, k);
    }

    /// Returns the tree of the first node made. Children come after their
    /// parent, so taking the nodes from the last completes each before its
    /// parent needs it, without recursion.
    pub(crate) fn finish(mut self) -> Option<Rc<Node>> {
        while let Some(Slot { mut node, parent, .. }) = self.slots.pop() {
            node.kids.reverse();
            let node = Rc::new(node);
            if self.slots.is_empty() {
                return Some(node);
            }
            if let Some(p) = parent.and_then(|p| self.slots.get_mut(p)) {
                if p.node.kids.is_empty() {
                    p.node.kids.reserve_exact(p.kids);
                }
                p.node.kids.push(node);
            }
        }
        None
    }
}
