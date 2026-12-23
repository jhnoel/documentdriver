use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::{Kind, Node};
use std::collections::HashSet;
use std::rc::Rc;

// Regions. A Handle from Target edits inside one unit; some edits cross
// units (settling a paragraph mark joins two paragraphs, rejecting a row
// insertion removes the row, accepting a cell deletion removes the cell).
// A region is a Handle whose scope is several units at once: a range of
// sibling units, a story, or a whole part. The structural verbs
// (structure.rs) work on any element of the region, units included, and
// refuse everything outside it; there is no second verb set.
//
// A region declares its write set when it is opened, from the
// operation's intent (the scope its selector names), never at mutation
// time: the range's container may change its own content and its list of
// units, and each unit in the region (nested ones included) may change
// its content and its own list of units. Verify then holds the part to
// that declaration: every unit outside the region stays byte for byte.
//
// Private returns a region over a private copy of a part that is never
// saved (the HTML projection's settled views): it declares into a write
// set nothing verifies.

/// region is a Handle's scope when it is a region.
#[derive(Clone, Default)]
pub(crate) struct Region {
    /// members are the units of a range (and their content); root, for a
    /// story or a part, is the element whose content is the region.
    pub(crate) members: NodeSet,
    pub(crate) root: Option<Node>,
    /// For a range: its container, and the workspace's created elements
    /// when it opened (those with a seq below since). An element created since and
    /// placed in the container belongs to the range with its content: a
    /// unit the region placed among its members is the region's.
    pub(crate) container: Option<Node>,
    pub(crate) since: usize,
}

impl Region {
    /// owns reports whether e is in the region: a member or inside one, an
    /// element the range created among its members or inside one, or
    /// strictly inside the root.
    pub(crate) fn owns(&self, w: &Workspace, e: Node, label: &str) -> Result<()> {
        for p in ancestors(e) {
            if self.members.contains(&p) || (p != e && Some(p) == self.root) {
                return Ok(());
            }
            if self.container.is_some() && p.parent() == self.container && self.created_since(w, p)
            {
                return Ok(());
            }
        }
        Err(wrapf!(
            err_outside(),
            "{} is not in region {label}",
            e.name()
        ))
    }

    /// createdSince reports whether the workspace created e after the range
    /// opened.
    pub(crate) fn created_since(&self, w: &Workspace, e: Node) -> bool {
        w.created
            .borrow()
            .get(&e)
            .is_some_and(|c| c.seq >= self.since)
    }
}

gostd::sentinel! {
    /// ErrRegion is returned when a region's bounds are not one container's
    /// units.
    pub fn err_region = "edit: a region is a run of one container's units"
}

impl Workspace {
    /// declareAll declares unit u and every unit inside it as both target and
    /// container. A unit declared so before and unchanged since holds the
    /// same units still, so it is not walked again.
    pub(crate) fn declare_all(&self, part: &str, u: Node) {
        let mut whole = self.whole.borrow_mut();
        let mut units = Vec::new();
        u.walk(&mut |n| {
            if n.kind() == Kind::ElementNode && (n == u || self.is_unit(n)) {
                if !n.modified() && !whole.insert(n) {
                    return false;
                }
                units.push(n);
            }
            true
        });
        self.ws.declare_units(part, &units);
        debug_assert!(
            self.all_declared(part, u),
            "a unit inside one declared whole is not declared"
        );
    }

    /// all_declared reports whether every unit of u is declared a target and
    /// a container: the declarations of a walk that skips nothing.
    fn all_declared(&self, part: &str, u: Node) -> bool {
        let sets = [self.ws.targets(part), self.ws.containers(part)]
            .map(|s| s.into_iter().collect::<HashSet<_>>());
        let mut all = true;
        u.walk(&mut |n| {
            if n.kind() == Kind::ElementNode && (n == u || self.is_unit(n)) {
                all &= sets.iter().all(|s| s.contains(&n));
            }
            all
        });
        all
    }

    /// Range opens a region over the sibling units first to last (inclusive)
    /// of one container in part, and whatever lies between them: units may be
    /// joined, split, removed or rewritten, and new ones placed among them.
    /// The container is declared a target and a container (its content
    /// between the units may change, a removed bookmark between two joined
    /// paragraphs); every unit from first to last, and every unit inside
    /// them, likewise. label names the region in errors.
    pub fn range(
        self: &Rc<Self>,
        part: &str,
        label: &str,
        first: impl Into<Option<Node>>,
        last: impl Into<Option<Node>>,
    ) -> Result<Rc<Handle>> {
        let (Some(first), Some(last)) = (first.into(), last.into()) else {
            return Err(err_region());
        };
        let Some(c) = first.parent() else {
            return Err(err_region());
        };
        if last.parent() != Some(c) || !self.is_unit(first) || !self.is_unit(last) {
            return Err(err_region());
        }
        let mut members = Vec::new();
        for e in c.elements_seq().skip_while(|&e| e != first) {
            members.push(e);
            if e == last {
                break;
            }
        }
        if members.last() != Some(&last) {
            return Err(err_region());
        }
        self.ws.declare_target(part, c);
        self.ws.declare_container(part, c);
        for &e in &members {
            if self.is_unit(e) {
                self.declare_all(part, e);
            }
        }
        let since = self.created.borrow().len();
        let reg = Region {
            members: members.into_iter().collect(),
            root: None,
            container: Some(c),
            since,
        };
        Ok(self.handle(part, label, &[c], Some(reg)))
    }

    /// Story opens a region over the content of root, a story's container
    /// (a body, a header's root, a cell, a comment): everything inside it may
    /// change. root itself stays in place; it is declared a target and a
    /// container, as is every unit inside it.
    pub fn story(self: &Rc<Self>, part: &str, label: &str, root: Node) -> Rc<Handle> {
        self.ws.declare_target(part, root);
        self.ws.declare_container(part, root);
        self.declare_all(part, root);
        self.handle(
            part,
            label,
            &[root],
            Some(Region {
                root: Some(root),
                ..Region::default()
            }),
        )
    }

    /// Part opens a region over the whole of part's root element, declaring
    /// the part as changing as a whole and every unit in it as a target and a
    /// container.
    pub fn part(self: &Rc<Self>, part: &str) -> Result<Rc<Handle>> {
        let Some(root) = self.tree(part)?.root() else {
            return Err(errorf!("edit: {part} has no root element"));
        };
        self.ws.declare_part(part);
        Ok(self.story(part, part, root))
    }
}

/// Private returns a region over the content of root, an element of a
/// private copy of a part that is never saved, for a format f. Its
/// declarations go to a write set nothing verifies, and what it creates
/// is recorded only in it.
pub fn private(f: &Format, root: Node) -> Rc<Handle> {
    let w = Rc::new(Workspace::over(None, f));
    w.handle(
        "private",
        "private copy",
        &[root],
        Some(Region {
            root: Some(root),
            ..Region::default()
        }),
    )
}

impl Handle {
    /// IsRegion reports whether the handle is a region.
    pub fn is_region(&self) -> bool {
        self.reg.is_some()
    }

    /// Workspace returns the workspace the handle edits through.
    pub fn workspace(&self) -> &Rc<Workspace> {
        &self.w
    }
}
