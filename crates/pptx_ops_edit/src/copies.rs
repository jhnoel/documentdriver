use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// InputSource returns the element of the input that element n was
    /// copied from, following copies of copies through the edit core's
    /// provenance (core.Workspace.SourceOf), or nil when n is not a copy or
    /// its chain ends at an element the plan created fresh. The walk stops at
    /// a repeated element, so a cycle (never recorded by the core) gives nil.
    pub fn input_source(&self, n: Node) -> Option<Node> {
        todo!()
    }

    /// CreatedObjects returns every object on slide part that the plan
    /// created and that is still on the slide, mapped to the object of the
    /// slide it was copied from (InputSource): a copy object.duplicate made,
    /// and each object inside a copied group. An object the plan made fresh
    /// (object.add, group.create), or a copy whose source is no longer on
    /// the slide (a later operation deleted it, so its address cannot be
    /// derived from the tree), maps to the zero Ref. An object of the input
    /// that group.create moved into a group the plan made is not listed: it
    /// is the input's (core.Workspace.Made).
    pub fn created_objects(&self, part: &str) -> std::result::Result<std::collections::BTreeMap<Ref, Ref>, gostd::Error> {
        todo!()
    }
}
