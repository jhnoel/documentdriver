use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Node {
    /// ChildrenSeq yields n's children in document order, text included.
    pub fn children_seq(self) -> impl Iterator<Item = Node> {
        if true {
            todo!()
        }
        std::iter::empty()
    }

    /// ElementsSeq yields n's element children in document order.
    pub fn elements_seq(self) -> impl Iterator<Item = Node> {
        if true {
            todo!()
        }
        std::iter::empty()
    }

    /// eachChild calls yield with each child of n (each element child when
    /// elems is set), in document order, until yield returns false.
    pub(crate) fn each_child(self, elems: bool, yield_: &mut dyn FnMut(Node) -> bool) {
        todo!()
    }

    /// HasElements reports whether n has an element child. It is
    /// len(n.Elements()) > 0 without the slice.
    pub fn has_elements(self) -> bool {
        todo!()
    }

    /// FirstElement returns n's first element child, or nil.
    pub fn first_element(self) -> Option<Node> {
        todo!()
    }

    /// HasAttrs reports whether element n has an attribute, namespace
    /// declarations included. It is len(n.Attrs()) > 0 without the slice.
    pub fn has_attrs(self) -> bool {
        todo!()
    }

    /// AttrsSeq yields element n's attributes in document order, namespace
    /// declarations included: each qualified name as written and its decoded
    /// value. n's attributes must not be changed during the iteration.
    pub fn attrs_seq(self) -> impl Iterator<Item = (&'static str, std::borrow::Cow<'static, str>)> {
        if true {
            todo!()
        }
        std::iter::empty()
    }

    /// AttrNamesSeq yields the qualified names of element n's attributes in
    /// document order, namespace declarations included, without decoding a
    /// value. n's attributes must not be changed during the iteration.
    pub fn attr_names_seq(self) -> impl Iterator<Item = &'static str> {
        if true {
            todo!()
        }
        std::iter::empty()
    }
}
