use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::{Kind, Node};
use std::collections::BTreeMap;

// Units are the elements a container holds in a repeated slot: the
// objects of a shape tree or group, the paragraphs and tables of a
// document body. A format inserts, moves and deletes them whole through
// the workspace, at a Position, and the workspace declares the
// containers (and, for a deletion, the unit) in the write set.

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
        self.container
    }

    /// Holds reports whether u already stands at p: inserting it there would
    /// leave it where it is.
    pub fn holds(self, u: Node) -> bool {
        match self.after {
            Some(a) => a == u || next(a) == Some(u),
            None => u.parent() == self.container && next(u) == self.before,
        }
    }

    /// host returns the container, failing for a position in none (next to
    /// a detached element).
    fn host(self) -> Result<Node> {
        self.container
            .ok_or_else(|| errorf!("edit: the position is in no container"))
    }
}

/// next returns the element after e among its parent's elements, or nil.
/// It follows the tree's sibling links: time proportional to the nodes
/// it skips, no allocation.
pub(crate) fn next(e: Node) -> Option<Node> {
    std::iter::successors(e.next_sibling(), |s| s.next_sibling())
        .find(|s| s.kind() == Kind::ElementNode)
}

/// Before is immediately before element e, in e's parent.
pub fn before(e: Node) -> Position {
    Position {
        container: e.parent(),
        before: Some(e),
        after: None,
    }
}

/// After is after element e in e's parent: before the element that
/// follows it (skipping skip, a unit being moved), or at the end.
/// Whitespace after e stays with e.
pub fn after(e: Node, skip: impl Into<Option<Node>>) -> Position {
    let skip = skip.into();
    let n = next(e).and_then(|n| if Some(n) == skip { next(n) } else { Some(n) });
    Position {
        container: e.parent(),
        before: n,
        after: None,
    }
}

/// JustAfter is immediately after element e, before anything that
/// follows it (whitespace included), so that deleting e later leaves the
/// new unit exactly where e was.
pub fn just_after(e: Node) -> Position {
    Position {
        container: e.parent(),
        before: None,
        after: Some(e),
    }
}

/// Into is at the end of container c: right after its last element, or,
/// when c holds no element, as its only element content. It is for lists
/// in vocabularies the schema tables do not cover whose content is one
/// repeated element (w15:commentsEx, w16cid:commentsIds); a tabulated
/// container is placed with SlotEnd.
pub fn into(c: Node) -> Position {
    match prev_element(c, None) {
        Some(e) => after(e, None),
        None => Position {
            container: Some(c),
            before: None,
            after: None,
        },
    }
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
    pub fn slot_end(
        &self,
        c: Node,
        typ: &str,
        member: &Name,
        front: bool,
        except: impl Into<Option<Node>>,
        mut also: Option<&mut dyn FnMut(Node) -> bool>,
    ) -> Result<Position> {
        let except = except.into();
        let Some(slots) = ooxml_schema::slots(typ) else {
            return Err(wrapf!(err_unknown_parent(), "{typ}"));
        };
        let Some(slot) = slot_index(slots, member.ns.table, &member.local) else {
            return Err(wrapf!(err_not_a_child(), "{member} in {typ}"));
        };
        let (mut first_member, mut first_later, mut last_known, mut first_el) =
            (None, None, None, None);
        for e in c.elements_seq() {
            if Some(e) == except {
                continue;
            }
            first_el.get_or_insert(e);
            let mut k = self.slot_of(slots, e);
            if also.as_mut().is_some_and(|also| also(e)) {
                k = Some(slot);
            }
            // Unknown elements (extensions) never stop a placement; they
            // stay attached to the element before them.
            let Some(k) = k else { continue };
            if k == slot {
                first_member.get_or_insert(e);
            } else if k > slot {
                first_later.get_or_insert(e);
            }
            if k <= slot && first_later.is_none() {
                last_known = Some(e);
            }
        }
        let before = if !front && first_member.is_some() {
            first_member
        } else if first_later.is_some() {
            first_later
        } else if last_known.is_some() {
            None
        } else {
            first_el // only unknown elements: first, ahead of them
        };
        Ok(Position {
            container: Some(c),
            before,
            after: None,
        })
    }

    /// Parse parses frag, a fragment to insert at or under element at, with
    /// the prefixes ns resolves (as in tree.ParseFragment) mapped to the
    /// vocabulary's family members in scope at at (Vocab.Remap). The nodes are
    /// detached: Insert places them.
    ///
    /// Prefixes the fragment uses that ns does not name resolve as they are in
    /// scope at at, so the detached nodes already know their namespaces
    /// (Space) before Insert or PlaceNew places them.
    pub fn parse(&self, at: Node, frag: &[u8], ns: &BTreeMap<String, String>) -> Result<Vec<Node>> {
        let mut all = in_scope(at);
        all.extend(self.f.vocab.remap(at, ns));
        ooxml_tree::parse_fragment(frag, &all)
    }

    /// Copy returns a detached copy of element u, parsed from its bytes with
    /// every namespace binding in scope at u, for Insert.
    pub fn copy(&self, u: Node) -> Result<Node> {
        let nodes = ooxml_tree::parse_fragment(&u.bytes(), &in_scope(u))?;
        let &[n] = nodes.as_slice() else {
            return Err(errorf!("edit: copy did not parse as one element"));
        };
        self.note_copy(n, u, true);
        Ok(n)
    }

    /// Original returns a detached copy of element n of part as the input
    /// held it: parsed from the part's original bytes at n's span, with
    /// every namespace binding in scope at n, whatever the plan has changed
    /// in n since. ok is false when n was not parsed from the part (the plan
    /// made it, or copied it from elsewhere). Nodes keep their span when
    /// they are modified or moved, so the copy is n's own input form; it is
    /// for reading, and the same one each time while nobody changes it.
    pub fn original(&self, part: &str, n: Node) -> Result<Option<Node>> {
        let doc = self.tree(part)?;
        if n.span_in(doc).is_none() {
            return Ok(None);
        }
        if let Some(&o) = self.originals.borrow().get(&n)
            && !o.modified()
            && o.parent().is_none()
        {
            return Ok(Some(o));
        }
        let nodes = ooxml_tree::parse_fragment(input_bytes(doc, n).as_bytes(), &in_scope(n))?;
        let &[o] = nodes.as_slice() else {
            return Err(errorf!("edit: original did not parse as one element"));
        };
        self.originals.borrow_mut().insert(n, o);
        Ok(Some(o))
    }
}

impl Handle {
    /// OriginalBranch returns the input form of branch i's element
    /// (Workspace.Original): ok is false for an element the plan made.
    /// Handle.Original (originals.go) gives an element's input bytes.
    pub fn original_branch(&self, i: i64) -> Result<Option<Node>> {
        self.w.original(&self.part, self.elem(i))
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
    pub fn insert(&self, part: &str, p: Position, n: Node, set: &[NodeAttr]) -> Result<()> {
        if n.parent().is_some() {
            return Err(errorf!("edit: Insert takes a detached unit"));
        }
        for a in set {
            if !ancestors(a.node).any(|x| x == n) {
                return Err(errorf!(
                    "edit: attribute {} is for an element outside the unit",
                    a.name
                ));
            }
        }
        for a in set {
            a.node.set_attr(&a.name, &a.value)?;
        }
        self.ws.declare_container(part, p.host()?);
        put(p, n)?;
        self.record(part, &[n]);
        Ok(())
    }
}

/// put inserts the detached unit n at p.
pub(crate) fn put(p: Position, n: Node) -> Result<()> {
    let c = p.host()?;
    match (p.after, p.before) {
        (Some(a), _) => c.insert_after(n, a),
        (None, Some(b)) => c.insert_before(n, b),
        (None, None) => c.append_child(n),
    }
}

impl Workspace {
    /// Move moves unit u of part, bytes unchanged, to p, declaring its
    /// container and p's as containers of the plan. Moving a unit to where it
    /// stands changes nothing and declares nothing.
    pub fn move_(&self, part: &str, u: Node, p: Position) -> Result<()> {
        if p.holds(u) {
            return Ok(());
        }
        if p.before == Some(u) || p.after == Some(u) {
            return Err(errorf!("edit: a unit cannot be placed relative to itself"));
        }
        let Some(from) = u.parent() else {
            return Err(errorf!(
                "edit: Move takes an attached unit; Insert places new ones"
            ));
        };
        self.ws.declare_container(part, from);
        self.ws.declare_container(part, p.host()?);
        self.note_placed(&[u]);
        from.remove_child(u)?;
        put(p, u)
    }

    /// Delete removes unit u of part, declaring it as a target of the plan
    /// and its container as a container.
    pub fn delete(&self, part: &str, u: Node) -> Result<()> {
        let Some(from) = u.parent() else {
            return Err(errorf!("edit: Delete takes an attached unit"));
        };
        self.ws.declare_container(part, from);
        self.ws.declare_target(part, u);
        from.remove_child(u)
    }
}
