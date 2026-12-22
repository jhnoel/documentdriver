use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// checkSchema checks a part whose root is a WordprocessingML root element.
pub(crate) fn check_schema(d: &Document, part: &str, m: &Rc<ContentModel>, findings: &Rc<Findings>) {
    todo!()
}

/// ignorableNamespaces returns the namespaces mc:Ignorable declares
/// anywhere in the part.
pub(crate) fn ignorable_namespaces(d: &Document) -> std::collections::BTreeMap<String, bool> {
    todo!()
}

#[derive(Clone)]
pub(crate) struct SchemaChecker {
    pub(crate) part: String,
    pub(crate) m: Rc<ContentModel>,
    pub(crate) findings: Rc<Findings>,
    pub(crate) ignorable: std::collections::BTreeMap<String, bool>,
    /// counts and stack are scratch shared by every element: an
    /// element's child counts (by childModel.index) are read before its
    /// children are checked, and stack holds the children to descend
    /// into, each element's above its parent's.
    pub(crate) counts: Vec<i64>,
    pub(crate) stack: Vec<Descent>,
}

impl SchemaChecker {
    /// add records a schema fault located at element n: the element whose
    /// attributes, counts or text are wrong, or the child that is out of
    /// place.
    pub(crate) fn add(&self, n: &Rc<Element>, message: &str) {
        todo!()
    }

    /// skipped reports whether namespace ns is skipped by schema checking.
    pub(crate) fn skipped(&self, ns: &str) -> bool {
        todo!()
    }
}

#[derive(Clone)]
pub(crate) struct Descent {
    pub(crate) el: Rc<Element>,
    pub(crate) kind: String,
}

/// contentState is what checking an element's children carries from one
/// child to the next.
#[derive(Clone)]
pub(crate) struct ContentState {
    pub(crate) n: Rc<Element>,
    pub(crate) tm: Rc<TypeModel>,
    pub(crate) highest: i64,
    pub(crate) run_properties: bool,
    pub(crate) extension: bool,
}

impl SchemaChecker {
    /// element checks n against complex type kind, then its children; the
    /// recursion follows the tree, whose depth the tokenizer bounds.
    pub(crate) fn element(&mut self, n: &Rc<Element>, kind: &str) {
        todo!()
    }

    /// children checks the element children of n (the element being checked,
    /// or an mc:Fallback inside it) in order, reading each
    /// mc:AlternateContent as its Fallback's children (depth bounded by the
    /// tree).
    pub(crate) fn children(&mut self, n: &Element, st: &mut ContentState) {
        todo!()
    }
}

/// admitted reports whether a wildcard list admits namespace ns.
pub(crate) fn admitted(any_ns: &[String], ns: &str) -> bool {
    todo!()
}
