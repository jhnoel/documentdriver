use crate::*;
use ooxml_xmlscan::decode_attr;
use std::borrow::Cow;

// The iterators below walk a node's children and attributes without
// building a Vec. They are the allocation-free counterparts of
// children, elements and attrs.
//
// A child iterator may be used to edit the tree: when the loop body
// removes, moves or replaces the child it was just given, the iteration
// goes on with the child that followed it, as long as that one is still
// a child of n; otherwise it stops. Children the body inserts after the
// one it was given are not visited, nor are those it inserts before. A
// child the body moves to the end of n is met again there, so a body
// that moves every child it is given to the end never finishes.

/// The iterator of [`Node::each_child`].
pub(crate) struct ChildIter {
    pub(crate) n: Node,
    /// next is the child to give next, read when the one before it was given.
    pub(crate) next: Option<Node>,
    pub(crate) elems: bool,
}

impl Iterator for ChildIter {
    type Item = Node;

    fn next(&mut self) -> Option<Node> {
        let mut c = self
            .next
            .take()
            .filter(|c| c.0.parent.get() == Some(self.n))?;
        while self.elems && c.0.kind.get() != Kind::ElementNode {
            c = c.0.next.get()?;
        }
        self.next = c.0.next.get();
        Some(c)
    }
}

/// The iterator of [`Node::each_attr`].
pub(crate) struct AttrIter {
    /// n is the element, None when there is nothing to read.
    pub(crate) n: Option<Node>,
    /// own is set to read the attributes n owns, not its start tag's.
    pub(crate) own: bool,
    /// pos is the index of the next owned attribute, or where to read on
    /// in the source.
    pub(crate) pos: usize,
}

impl Iterator for AttrIter {
    type Item = Attr;

    fn next(&mut self) -> Option<Attr> {
        let n = self.n?;
        if self.own {
            let a = n.0.x.get()?.attrs.borrow().get(self.pos).copied()?;
            self.pos += 1;
            return Some(a);
        }
        let Some((a, next)) = n.scan_attr(self.pos) else {
            self.n = None;
            return None;
        };
        self.pos = next;
        Some(a)
    }
}

impl Node {
    /// ChildrenSeq yields n's children in document order, text included.
    pub fn children_seq(self) -> impl Iterator<Item = Node> {
        self.each_child(false)
    }

    /// ElementsSeq yields n's element children in document order.
    pub fn elements_seq(self) -> impl Iterator<Item = Node> {
        self.each_child(true)
    }

    /// eachChild iterates over each child of n (each element child when
    /// elems is set), in document order.
    pub(crate) fn each_child(self, elems: bool) -> ChildIter {
        ChildIter {
            n: self,
            next: self.0.first.get(),
            elems,
        }
    }

    /// HasElements reports whether n has an element child. It is
    /// len(n.Elements()) > 0 without the slice.
    pub fn has_elements(self) -> bool {
        self.first_element().is_some()
    }

    /// FirstElement returns n's first element child, or nil.
    pub fn first_element(self) -> Option<Node> {
        self.each_child(true).next()
    }

    /// HasAttrs reports whether element n has an attribute, namespace
    /// declarations included. It is len(n.Attrs()) > 0 without the slice.
    pub fn has_attrs(self) -> bool {
        self.first_attr().is_some()
    }

    /// AttrsSeq yields element n's attributes in document order, namespace
    /// declarations included: each qualified name as written and its decoded
    /// value. n's attributes must not be changed during the iteration.
    pub fn attrs_seq(self) -> impl Iterator<Item = (&'static str, Cow<'static, str>)> {
        self.each_attr().map(|a| (a.name, decode_attr(a.raw)))
    }

    /// AttrNamesSeq yields the qualified names of element n's attributes in
    /// document order, namespace declarations included, without decoding a
    /// value. n's attributes must not be changed during the iteration.
    pub fn attr_names_seq(self) -> impl Iterator<Item = &'static str> {
        self.each_attr().map(|a| a.name)
    }
}
