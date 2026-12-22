use crate::*;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

// Nodes come from a slab: fixed chunks of nodes, each one allocation, never
// grown or moved, and leaked. A node is never taken back, even when it is
// removed from its tree: handles to it are kept in many places. Every parse
// and every node built in code takes its nodes from the thread's current
// chunk, so a small fragment wastes none.

/// The most nodes a chunk holds.
pub(crate) const SLAB_MAX: usize = 1024;

thread_local! {
    /// The free tail of the current chunk.
    static CHUNK: Cell<&'static [NodeData]> = const { Cell::new(&[]) };
    /// The size of the chunk after this one.
    static NEXT: Cell<usize> = const { Cell::new(64) };
    /// Nodes that nothing refers to any more: scan's transient ones, and
    /// the holders of fragments.
    static SPARE: RefCell<Vec<Node>> = const { RefCell::new(Vec::new()) };
    /// Sources that nothing refers to any more.
    static SPARE_SOURCES: RefCell<Vec<&'static Source>> = const { RefCell::new(Vec::new()) };
    /// The strings intern has kept.
    static NAMES: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// newNode returns a zeroed node.
pub(crate) fn new_node() -> Node {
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

/// spare_node returns a zeroed node that [`give_back`] is to be called on,
/// one given back before if there is one.
pub(crate) fn spare_node() -> Node {
    SPARE.with_borrow_mut(Vec::pop).unwrap_or_else(new_node)
}

/// give_back takes back a node that nothing refers to any more.
pub(crate) fn give_back(n: Node) {
    let d = n.0;
    d.parent.set(None);
    d.first.set(None);
    d.next.set(None);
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
    SPARE.with_borrow_mut(|s| s.push(n));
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
pub(crate) fn intern(s: &str) -> &'static str {
    if let Some(kept) = NAMES.with_borrow(|names| names.get(s).copied()) {
        return kept;
    }
    let kept = keep(s.to_string());
    NAMES.with_borrow_mut(|names| names.insert(kept));
    kept
}
