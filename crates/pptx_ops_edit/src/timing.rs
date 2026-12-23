use crate::*;
use gostd::{strconv, strings};
use ooxml_tree::{Kind, Node};
use pptx_derive::{PML, is};

impl Handle {
    /// ParagraphTargets returns the elements by which the slide's animations
    /// name paragraphs of the object (p:spTgt/p:txEl/p:pRg, with the first and
    /// the last paragraph, counting from 0, in st and end). It is empty for a
    /// table cell, and for an object whose id another object of the slide has
    /// too, since the animation may be the other one's.
    pub fn paragraph_targets(&self) -> Vec<Node> {
        let mut out = Vec::new();
        let Ok((doc, st)) = self.w.sp_tree(&self.ref_.part) else {
            return out;
        };
        let Some(root) = doc.root().filter(|_| !self.cell) else {
            return out;
        };
        let id = strings::trim_space(&self.ref_.id);
        // The objects are in p:cSld; the timing tree is beside it.
        for c in root.elements_seq().filter(|c| !is(*c, PML, "cSld")) {
            c.walk(&mut |n| {
                if is(n, PML, "pRg")
                    && let Some(tx) = n.parent().filter(|p| is(*p, PML, "txEl"))
                    && let Some(shape) = tx.parent().filter(|p| is(*p, PML, "spTgt"))
                    && strings::trim_space(&shape.attr("spid").unwrap_or_default()) == id
                {
                    out.push(n);
                }
                n.kind() == Kind::ElementNode
            });
        }
        if out.is_empty() {
            return out;
        }
        let own: Vec<Node> = (0..self.branches()).map(|i| self.elem(i)).collect();
        let mut shared = false;
        st.walk(&mut |n| {
            if is_object(n) && strings::trim_space(&object_id(n)) == id && !own.contains(&n) {
                shared = true;
            }
            !shared && n.kind() == Kind::ElementNode
        });
        if shared {
            out.clear();
        }
        out
    }

    /// MoveParagraphTargets makes targets (ParagraphTargets) name the same
    /// paragraphs after an edit that moved paragraph i to moves[i] (None: not
    /// known). It changes all of them or, when the paragraphs one names were
    /// not all kept side by side in their order, none. The slide's root is
    /// declared as a target when something changes: the timing tree is in no
    /// object.
    pub fn move_paragraph_targets(
        &self,
        targets: &[Node],
        moves: &[Option<usize>],
    ) -> std::result::Result<(), gostd::Error> {
        let mut edges = Vec::new();
        let ends = run_ends(moves);
        for &t in targets {
            let Some((first, last)) = paragraph_range(t).filter(|(_, last)| *last < moves.len())
            else {
                return Ok(());
            };
            let Some(to) = moves[first] else {
                return Ok(());
            };
            if last > ends[first] {
                return Ok(());
            }
            if to != first {
                edges.push((t, "st", to));
                edges.push((t, "end", to + (last - first)));
            }
        }
        if edges.is_empty() {
            return Ok(());
        }
        let part = &self.ref_.part;
        let root = self.w.tree(part)?.root();
        let slide = (self.w.core).target(part, &slide_name(part), root.as_slice());
        for (el, name, v) in edges {
            slide.set_node_attr(el, name, &v.to_string())?;
        }
        Ok(())
    }
}

/// runEnds returns, for each paragraph i of moves with a known place, the
/// last one of the run from i on that is still side by side in its order.
fn run_ends(moves: &[Option<usize>]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..moves.len()).collect();
    for i in (1..moves.len()).rev() {
        if moves[i].is_some() && moves[i] == moves[i - 1].map(|to| to + 1) {
            out[i - 1] = out[i];
        }
    }
    out
}

/// paragraphRange returns the first and the last paragraph a p:pRg names,
/// when both are stated and in order.
fn paragraph_range(prg: Node) -> Option<(usize, usize)> {
    let edge = |name| {
        let v = prg.attr(name).unwrap_or_default();
        let n = strconv::atoi(strings::trim_space(&v)).ok()?;
        usize::try_from(n).ok()
    };
    let (first, last) = (edge("st")?, edge("end")?);
    (first <= last).then_some((first, last))
}

/// A run ends where the next paragraph is not kept, or not just after the
/// one before it.
#[test]
fn run_ends_at_each_break() {
    let at = |v: &[i64]| -> Vec<Option<usize>> { v.iter().map(|m| (*m).try_into().ok()).collect() };
    let cases: [(&[i64], &[usize]); 6] = [
        (&[], &[]),
        (&[0], &[0]),
        (&[1, 2, 3], &[2, 2, 2]),
        (&[0, 2, 3, -1, 4, 5], &[0, 2, 2, 3, 5, 5]),
        (&[0, 1, -1, -1], &[1, 1, 2, 3]),
        (&[2, 1, 0], &[0, 1, 2]),
    ];
    for (moves, want) in cases {
        assert_eq!(run_ends(&at(moves)), want, "{moves:?}");
    }
}
