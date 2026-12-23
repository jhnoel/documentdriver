use crate::*;
use ooxml_tree::Node;

/// groupAnchor is where one shape a group the plan made took in stood
/// before: the shape, and the nodes (any kind, whitespace included)
/// that followed and preceded it in its container; nil at either end.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GroupAnchor {
    pub(crate) shape: Node,
    pub(crate) next: Option<Node>,
    pub(crate) prev: Option<Node>,
}

impl Workspace {
    /// noteGrouped records, before GroupShapes moves them, where the shapes
    /// nodes stand in their container, for the group g it makes.
    pub(crate) fn note_grouped(&self, g: Node, nodes: &[Node]) {
        let anchors = nodes
            .iter()
            .map(|&n| GroupAnchor {
                shape: n,
                next: n.next_sibling(),
                prev: n.prev_sibling(),
            })
            .collect();
        self.grouped.borrow_mut().insert(g, anchors);
    }

    /// sameGrouped reports whether kids, in paint order, are exactly the
    /// shapes the plan grouped into g.
    pub(crate) fn same_grouped(&self, g: Node, kids: &[Node]) -> bool {
        let grouped = self.grouped.borrow();
        let anchors = grouped.get(&g).map_or(&[][..], Vec::as_slice);
        anchors.len() == kids.len() && anchors.iter().zip(kids).all(|(a, &k)| a.shape == k)
    }

    /// ungroupPos returns where Ungroup moves the i-th child of g (of kids,
    /// in paint order), the children being moved last first: when same
    /// (sameGrouped), where it stood before g was made, before the node
    /// that followed it or else just after the node that preceded it, when
    /// that node is in g's container now; otherwise before the child
    /// placed just before it in this loop, or before g for the last.
    pub(crate) fn ungroup_pos(
        &self,
        g: Node,
        kids: &[Node],
        i: i64,
        same: bool,
    ) -> ooxml_edit::Position {
        let container = g.parent();
        let i = i as usize;
        if same {
            let anchor = self
                .grouped
                .borrow()
                .get(&g)
                .and_then(|a| a.get(i).copied());
            if let Some(a) = anchor {
                if let Some(next) = a.next.filter(|n| n.parent() == container) {
                    return ooxml_edit::before(next);
                }
                if let Some(prev) = a.prev.filter(|n| n.parent() == container) {
                    return ooxml_edit::just_after(prev);
                }
            }
        }
        match kids.get(i + 1) {
            Some(&k) => ooxml_edit::before(k),
            None => ooxml_edit::before(g),
        }
    }
}
