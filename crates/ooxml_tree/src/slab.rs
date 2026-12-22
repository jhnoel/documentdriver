use crate::*;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

// Nodes come from a slab: fixed chunks of nodes, each one allocation, never
// grown or moved, and leaked. A node is not taken back by itself, even when
// it is removed from its tree: handles to it are kept in many places. Only
// a whole tree is, by a caller that knows of no handle left
// (Document::recycle). Every parse and every node built in code takes its
// nodes from those and then from the thread's current chunk, so a small
// fragment wastes none.

/// The most nodes a chunk holds.
pub(crate) const SLAB_MAX: usize = 1024;

thread_local! {
    /// The free tail of the current chunk.
    static CHUNK: Cell<&'static [NodeData]> = const { Cell::new(&[]) };
    /// The size of the chunk after this one.
    static NEXT: Cell<usize> = const { Cell::new(64) };
    /// Nodes that nothing refers to any more (scan's transient ones, the
    /// holders of fragments, recycled trees), linked by next.
    static SPARE: Cell<Option<Node>> = const { Cell::new(None) };
    /// Sources that nothing refers to any more.
    static SPARE_SOURCES: RefCell<Vec<&'static Source>> = const { RefCell::new(Vec::new()) };
    /// The strings intern has kept.
    static NAMES: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// newNode returns a zeroed node: a spare one if there is one.
pub(crate) fn new_node() -> Node {
    if let Some(n) = SPARE.get() {
        SPARE.set(n.0.next.take());
        return n;
    }
    CHUNK.with(|chunk| {
        let free = chunk.get();
        let (n, rest) = match free.split_first() {
            Some(first) => first,
            None => {
                let size = NEXT.get();
                NEXT.set((size * 2).min(SLAB_MAX));
                let nodes: Vec<NodeData> = (0..size).map(|_| NodeData::default()).collect();
                let chunk: &'static [NodeData] = Box::leak(nodes.into_boxed_slice());
                (&chunk[0], &chunk[1..])
            }
        };
        chunk.set(rest);
        Node(n)
    })
}

/// give_back takes back a node that nothing refers to any more.
pub(crate) fn give_back(n: Node) {
    let d = n.0;
    d.parent.set(None);
    d.first.set(None);
    d.prev.set(None);
    d.src.set(None);
    if let Some(x) = d.x.get() {
        x.name.set("");
        x.tag_end.set(0);
        x.local.set(0);
        x.raw.set(None);
        x.ns_hints.replace(None);
        x.attrs.borrow_mut().clear();
        x.ns.borrow_mut().clear();
    }
    d.start.set(0);
    d.end.set(0);
    d.tag_len.set(0);
    d.name_len.set(0);
    d.kind.set(Kind::default());
    d.flags.set(Flags::default());
    d.local.set(0);
    d.next.set(SPARE.replace(Some(n)));
}

impl Document {
    /// recycle takes the document's nodes back, for the trees made after it.
    /// The caller must hold no node of it, in a map or a list either: a
    /// handle kept would come to name a node of another tree. Strings taken
    /// from the tree stay valid.
    pub fn recycle(self) {
        let mut n = self.0;
        loop {
            // Down to the first leaf, back up when a node has no children
            // left; each child is unlinked as it is entered.
            if let Some(c) = n.0.first.get() {
                n.0.first.set(c.0.next.get());
                n = c;
                continue;
            }
            let up = n.0.parent.get();
            let done = n == self.0;
            give_back(n);
            match up {
                Some(up) if !done => n = up,
                _ => return,
            }
        }
    }
}

/// new_source returns a source for a tree that is kept.
pub(crate) fn new_source(s: &'static str) -> &'static Source {
    Box::leak(Box::new(Source { s: Cell::new(s) }))
}

/// spare_source returns a source that [`give_back_source`] is to be called on.
pub(crate) fn spare_source(s: &'static str) -> &'static Source {
    match SPARE_SOURCES.with_borrow_mut(Vec::pop) {
        Some(src) => {
            src.s.set(s);
            src
        }
        None => new_source(s),
    }
}

/// give_back_source takes back a source that no node refers to any more.
pub(crate) fn give_back_source(src: &'static Source) {
    src.s.set("");
    SPARE_SOURCES.with_borrow_mut(|s| s.push(src));
}

/// keep makes s live as long as the process, as the text of a tree does:
/// what [`parse_string`] and [`scan_string`] take.
pub fn keep(s: String) -> &'static str {
    if s.is_empty() { "" } else { Box::leak(s.into_boxed_str()) }
}

/// keep_cow is keep of a string that may be part of a kept one.
pub(crate) fn keep_cow(s: Cow<'static, str>) -> &'static str {
    match s {
        Cow::Borrowed(s) => s,
        Cow::Owned(s) => keep(s),
    }
}

/// intern is keep for names and namespaces, of which there are few: equal
/// strings are kept once.
pub fn intern(s: &str) -> &'static str {
    if let Some(kept) = NAMES.with_borrow(|names| names.get(s).copied()) {
        return kept;
    }
    let kept = keep(s.to_string());
    NAMES.with_borrow_mut(|names| names.insert(kept));
    kept
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// A tree made of a recycled one's nodes, whatever was done to them,
    /// shows nothing of it.
    #[test]
    fn recycled_nodes_are_new() {
        let first = r#"<a:r xmlns:a="u" a:x="1"><b> t </b><!-- c --><d y="2"/></a:r>"#;
        let second = r#"<r><p q="3">text</p><s/><?pi x?></r>"#;
        for _ in 0..3 {
            let d = parse_string(keep(first.to_string())).unwrap();
            let r = d.root().unwrap();
            r.set_attr("a:x", "changed");
            r.set_attr("z", "new");
            let kept = r.raw_string();
            let last = d.node();
            d.recycle();
            let d = parse_string(keep(second.to_string())).unwrap();
            assert!(d.node() == last, "the nodes are used again");
            assert_eq!(d.node().raw_string(), second);
            assert!(!d.node().modified());
            let r = d.root().unwrap();
            assert_eq!((r.local(), r.space(), r.attrs().len(), r.children_seq().count()), ("r", "", 0, 3));
            assert!(r.local_is("r") && !r.local_is("") && !r.local_is("rr"));
            assert!(kept.contains("changed") && kept.contains("new"));
            d.recycle();
        }
    }
}
