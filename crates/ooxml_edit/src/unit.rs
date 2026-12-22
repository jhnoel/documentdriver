use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Position is where Insert or Move puts a unit: in a container, before an
/// element (or at the end), or immediately after a sibling. Positions are
/// made only by SlotEnd, which reads the schema's child order, and by
/// Before, After and JustAfter, which are next to an existing element.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Position {
    pub(crate) container: Option<Node>,
    pub(crate) before: Option<Node>,
    pub(crate) after: Option<Node>,
}

impl Position {
    /// Container returns the element the position is in.
    pub fn container(self) -> Option<Node> {
        todo!()
    }

    /// Holds reports whether u already stands at p: inserting it there would
    /// leave it where it is.
    pub fn holds(self, u: Node) -> bool {
        todo!()
    }
}

/// next returns the element after e among its parent's elements, or nil.
/// It follows the tree's sibling links: time proportional to the nodes
/// it skips, no allocation.
pub(crate) fn next(e: Node) -> Option<Node> {
    todo!()
}

/// Before is immediately before element e, in e's parent.
pub fn before(e: Node) -> Position {
    todo!()
}

/// After is after element e in e's parent: before the element that
/// follows it (skipping skip, a unit being moved), or at the end.
/// Whitespace after e stays with e.
pub fn after(e: Node, skip: impl Into<Option<Node>>) -> Position {
    todo!()
}

/// JustAfter is immediately after element e, before anything that
/// follows it (whitespace included), so that deleting e later leaves the
/// new unit exactly where e was.
pub fn just_after(e: Node) -> Position {
    todo!()
}

/// Into is at the end of container c: right after its last element, or,
/// when c holds no element, as its only element content. It is for lists
/// in vocabularies the schema tables do not cover whose content is one
/// repeated element (w15:commentsEx, w16cid:commentsIds); a tabulated
/// container is placed with SlotEnd.
pub fn into(c: Node) -> Position {
    todo!()
}

impl Workspace {
    /// SlotEnd returns the front (after the last member, before any later
    /// slot) or the back (after any earlier slot, before the first member) of
    /// the repeated slot of member in container c, whose complex type is typ,
    /// by the schema table. Elements for which also reports true count as
    /// members (an object-level mc:AlternateContent); except, a unit being
    /// moved, is skipped. Elements the table does not know never stop it:
    /// with no known element to place against, the position is before the
    /// first element. It fails when typ is not tabulated or member is not in
    /// it.
    pub fn slot_end(&self, c: Node, typ: &str, member: &Name, front: bool, except: impl Into<Option<Node>>, also: Option<&mut dyn FnMut(Node) -> bool>) -> std::result::Result<Position, gostd::Error> {
        todo!()
    }

    /// Parse parses frag, a fragment to insert at or under element at, with
    /// the prefixes ns resolves (as in tree.ParseFragment) mapped to the
    /// vocabulary's family members in scope at at (Vocab.Remap). The nodes are
    /// detached: Insert places them.
    ///
    /// Prefixes the fragment uses that ns does not name resolve as they are in
    /// scope at at, so the detached nodes already know their namespaces
    /// (Space) before Insert or PlaceNew places them.
    pub fn parse(&self, at: Node, frag: &[u8], ns: &std::collections::BTreeMap<String, String>) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }

    /// Copy returns a detached copy of element u, parsed from its bytes with
    /// every namespace binding in scope at u, for Insert.
    pub fn copy(&self, u: impl Into<Option<Node>>) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// Original returns a detached copy of element n of part as the input
    /// held it: parsed from the part's original bytes at n's span, with
    /// every namespace binding in scope at n, whatever the plan has changed
    /// in n since. ok is false when n was not parsed from the part (the plan
    /// made it, or copied it from elsewhere). Nodes keep their span when
    /// they are modified or moved, so the copy is n's own input form; it is
    /// for reading and for ReplaceWith, never attached as it is to the part.
    pub fn original(&self, part: &str, n: Node) -> std::result::Result<Option<Option<Node>>, gostd::Error> {
        todo!()
    }
}

impl Handle {
    /// OriginalBranch returns the input form of branch i's element
    /// (Workspace.Original): ok is false for an element the plan made.
    /// Handle.Original (originals.go) gives an element's input bytes.
    pub fn original_branch(&self, i: i64) -> std::result::Result<Option<Option<Node>>, gostd::Error> {
        todo!()
    }
}

/// NodeAttr is an attribute to set on an element of a detached unit
/// before Insert places it (a new id).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeAttr {
    pub node: Node,
    pub name: String,
    pub value: String,
}

impl Workspace {
    /// Insert sets the attributes set on elements of the detached unit n (n
    /// itself or its descendants), then inserts n at p, declaring p's
    /// container in part as a container of the plan. It fails, changing
    /// nothing, when n is attached or an attribute's element is outside n.
    pub fn insert(&self, part: &str, p: Position, n: Node, set: &[NodeAttr]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// put inserts the detached unit n at p.
pub(crate) fn put(p: Position, n: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Workspace {
    /// Move moves unit u of part, bytes unchanged, to p, declaring its
    /// container and p's as containers of the plan. Moving a unit to where it
    /// stands changes nothing and declares nothing.
    pub fn move_(&self, part: &str, u: impl Into<Option<Node>>, p: Position) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Delete removes unit u of part, declaring it as a target of the plan
    /// and its container as a container.
    pub fn delete(&self, part: &str, u: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
