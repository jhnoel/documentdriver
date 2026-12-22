use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// region is a Handle's scope when it is a region.
#[derive(Clone, Default)]
pub(crate) struct Region {
    /// members are the units of a range (and their content); root, for a
    /// story or a part, is the element whose content is the region.
    pub(crate) members: std::collections::HashMap<Node, bool>,
    pub(crate) root: Option<Node>,
    /// For a range: its container, and the workspace's created elements
    /// when it opened (w.order[:since]). An element created since and
    /// placed in the container belongs to the range with its content: a
    /// unit the region placed among its members is the region's.
    pub(crate) container: Option<Node>,
    pub(crate) w: Option<Rc<Workspace>>,
    pub(crate) since: i64,
}

impl Region {
    /// owns reports whether e is in the region: a member or inside one, an
    /// element the range created among its members or inside one, or
    /// strictly inside the root.
    pub(crate) fn owns(&self, e: Node, label: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// createdSince reports whether the workspace created e after the range
    /// opened.
    pub(crate) fn created_since(&self, e: Node) -> bool {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrRegion is returned when a region's bounds are not one container's
    /// units.
    pub fn err_region = "edit: a region is a run of one container's units"
}

impl Workspace {
    /// declareAll declares unit u and every unit inside it as both target and
    /// container.
    pub(crate) fn declare_all(&self, part: &str, u: Node) {
        todo!()
    }

    /// Range opens a region over the sibling units first to last (inclusive)
    /// of one container in part, and whatever lies between them: units may be
    /// joined, split, removed or rewritten, and new ones placed among them.
    /// The container is declared a target and a container (its content
    /// between the units may change, a removed bookmark between two joined
    /// paragraphs); every unit from first to last, and every unit inside
    /// them, likewise. label names the region in errors.
    pub fn range(self: &Rc<Self>, part: &str, label: &str, first: impl Into<Option<Node>>, last: impl Into<Option<Node>>) -> std::result::Result<Rc<Handle>, gostd::Error> {
        todo!()
    }

    /// Story opens a region over the content of root, a story's container
    /// (a body, a header's root, a cell, a comment): everything inside it may
    /// change. root itself stays in place; it is declared a target and a
    /// container, as is every unit inside it.
    pub fn story(self: &Rc<Self>, part: &str, label: &str, root: Node) -> Rc<Handle> {
        todo!()
    }

    /// Part opens a region over the whole of part's root element, declaring
    /// the part as changing as a whole and every unit in it as a target and a
    /// container.
    pub fn part(self: &Rc<Self>, part: &str) -> std::result::Result<Rc<Handle>, gostd::Error> {
        todo!()
    }
}

/// Private returns a region over the content of root, an element of a
/// private copy of a part that is never saved, for a format f. Its
/// declarations go to a write set nothing verifies, and what it creates
/// is recorded only in it.
pub fn private(f: &Format, root: Node) -> Rc<Handle> {
    todo!()
}

impl Handle {
    /// IsRegion reports whether the handle is a region.
    pub fn is_region(&self) -> bool {
        todo!()
    }

    /// Workspace returns the workspace the handle edits through.
    pub fn workspace(&self) -> Rc<Workspace> {
        todo!()
    }
}
