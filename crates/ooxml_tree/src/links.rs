use crate::*;

impl Node {
    /// lastChild returns n's last child, or nil.
    pub(crate) fn last_child_(self) -> Option<Node> {
        self.0.first.get()?.0.prev.get()
    }

    /// prevSibling returns the child of n's parent before n, or nil.
    pub(crate) fn prev_sibling_(self) -> Option<Node> {
        if self.0.parent.get()?.0.first.get() == Some(self) {
            return None;
        }
        self.0.prev.get()
    }

    /// link inserts the detached node c into n's children before ref, a child
    /// of n, or at the end when ref is nil.
    pub(crate) fn link(self, c: Node, ref_: Option<Node>) {
        c.0.parent.set(Some(self));
        let Some(first) = self.0.first.get() else {
            self.0.first.set(Some(c));
            c.0.prev.set(Some(c));
            c.0.next.set(None);
            return;
        };
        // The child c goes before (whose prev is c's new one): the first one
        // holds the last child as its prev.
        let at = ref_.unwrap_or(first);
        let prev = at.0.prev.get();
        c.0.prev.set(prev);
        c.0.next.set(ref_);
        at.0.prev.set(Some(c));
        if ref_ == Some(first) {
            self.0.first.set(Some(c));
        } else if let Some(p) = prev {
            p.0.next.set(Some(c));
        }
    }

    /// unlink detaches c, a child of n.
    pub(crate) fn unlink(self, c: Node) {
        let (prev, next) = (c.0.prev.get(), c.0.next.get());
        if self.0.first.get() == Some(c) {
            self.0.first.set(next);
            if let Some(n) = next {
                n.0.prev.set(prev);
            }
        } else {
            if let Some(p) = prev {
                p.0.next.set(next);
            }
            if let Some(n) = next.or(self.0.first.get()) {
                n.0.prev.set(prev);
            }
        }
        c.0.parent.set(None);
        c.0.prev.set(None);
        c.0.next.set(None);
    }

    /// FirstChild returns n's first child, or nil.
    pub fn first_child(self) -> Option<Node> {
        self.0.first.get()
    }

    /// LastChild returns n's last child, or nil.
    pub fn last_child(self) -> Option<Node> {
        self.last_child_()
    }

    /// NextSibling returns the child of n's parent after n, or nil.
    pub fn next_sibling(self) -> Option<Node> {
        self.0.next.get()
    }

    /// PrevSibling returns the child of n's parent before n, or nil.
    pub fn prev_sibling(self) -> Option<Node> {
        self.prev_sibling_()
    }
}
