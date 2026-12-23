use crate::*;
use std::rc::Rc;

/// The nodes of a parse in the order they were made, a parent before its
/// children. The builder names a node by its index here, so it can add to
/// any open element; `finish` then builds the shared tree. The nodes are in
/// blocks of `BLOCK`, so that adding one moves none and `finish` gives the
/// memory back as it goes.
#[derive(Default)]
pub(crate) struct Slab {
    blocks: Vec<Vec<Slot>>,
}

/// The number of nodes in a block.
const BLOCK: usize = 256;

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
        if self.blocks.last().is_none_or(|b| b.len() == BLOCK) {
            // A small input gets a small first block.
            self.blocks.push(if self.blocks.is_empty() {
                Vec::new()
            } else {
                Vec::with_capacity(BLOCK)
            });
        }
        let full = (self.blocks.len() - 1) * BLOCK;
        let Some(last) = self.blocks.last_mut() else {
            return 0;
        };
        last.push(Slot {
            node,
            parent: None,
            last_kid: None,
            kids: 0,
        });
        full + last.len() - 1
    }

    /// Returns the slot at `i`.
    fn slot(&mut self, i: usize) -> &mut Slot {
        &mut self.blocks[i / BLOCK][i % BLOCK]
    }

    /// Takes the last slot off, and its block with it when it was the only
    /// one.
    fn pop(&mut self) -> Option<Slot> {
        let last = self.blocks.last_mut()?;
        let slot = last.pop();
        if last.is_empty() {
            self.blocks.pop();
        }
        slot
    }

    /// Returns the node at `i`.
    pub(crate) fn get(&self, i: usize) -> &Node {
        &self.blocks[i / BLOCK][i % BLOCK].node
    }

    /// Returns the node at `i` for a change.
    pub(crate) fn get_mut(&mut self, i: usize) -> &mut Node {
        &mut self.slot(i).node
    }

    /// Appends the node `k`, made after `p`, to the children of `p`.
    pub(crate) fn append_kid(&mut self, p: usize, k: usize) {
        self.slot(k).parent = Some(p);
        self.slot(p).last_kid = Some(k);
        self.slot(p).kids += 1;
    }

    /// Adds text to `n`, merging it into a trailing text node.
    pub(crate) fn append_text(&mut self, n: usize, s: &str, off: i64) {
        if let Some(k) = self.slot(n).last_kid
            && self.slot(k).node.tag.is_empty()
        {
            self.slot(k).node.text.push_str(s);
            return;
        }
        let k = self.node(Node {
            text: s.to_string(),
            off,
            ..Node::default()
        });
        self.append_kid(n, k);
    }

    /// Returns the tree of the first node made. Children come after their
    /// parent, so taking the nodes from the last completes each before its
    /// parent needs it, without recursion.
    pub(crate) fn finish(mut self) -> Option<Rc<Node>> {
        while let Some(Slot {
            mut node, parent, ..
        }) = self.pop()
        {
            node.kids.reverse();
            let node = Rc::new(node);
            if self.blocks.is_empty() {
                return Some(node);
            }
            if let Some(p) = parent {
                let p = self.slot(p);
                if p.node.kids.is_empty() {
                    p.node.kids.reserve_exact(p.kids);
                }
                p.node.kids.push(node);
            }
        }
        None
    }
}
