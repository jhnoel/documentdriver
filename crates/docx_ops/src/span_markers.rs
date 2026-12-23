use crate::*;
use docx_model::{next_element, prev_element};
use ooxml_tree::Node;

/// Edge says where new text goes among the range markers (the ends of
/// comments and bookmarks) at its insertion point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Edge {
    /// Right after the text before the point: text added to what is there.
    #[default]
    Joined,
    /// Right before the text after the point: the start of a replacement.
    Leading,
    /// Before the ranges that start there: text put before a selection.
    Before,
    /// After the ranges that end there: text put after a selection.
    After,
    /// After every marker there: text put at the end of the paragraph.
    Last,
}

/// Is n a run that holds a comment's reference and nothing else?
pub(crate) fn is_comment_mark(n: Node) -> bool {
    docx_model::is_w(n, "r") && {
        let mut content = n.elements_seq().filter(|c| !docx_model::is_w(*c, "rPr"));
        content
            .next()
            .is_some_and(|c| docx_model::is_w(c, "commentReference"))
            && content.next().is_none()
    }
}

/// Is n among the markers of a point: a marker, or a comment's mark?
fn at_point(n: Node) -> bool {
    docx_model::classify(n) == docx_model::LeafKind::KindMarker || is_comment_mark(n)
}

/// last_element is parent's last child element.
fn last_element(parent: Node) -> Option<Node> {
    let last = parent.last_child()?;
    if docx_model::is_element(last) {
        Some(last)
    } else {
        prev_element(last)
    }
}

/// range_end is the kind and id of the range the marker n starts (false) or
/// ends (true).
fn range_end(n: Node) -> Option<((String, String), bool)> {
    let local = n.local();
    let (kind, ends) = match (local.strip_suffix("Start"), local.strip_suffix("End")) {
        (Some(kind), _) => (kind, false),
        (_, Some(kind)) => (kind, true),
        _ => return None,
    };
    Some(((kind.into(), docx_model::attr_or(n, "id").into()), ends))
}

/// slot is the place edge gives new text among markers, those of one point,
/// as how many of them it goes after; None where they say nothing of it.
/// text reports whether text follows them.
fn slot(markers: &[Node], edge: Edge, text: bool) -> Option<usize> {
    match edge {
        Edge::Joined => return None,
        Edge::Leading => return text.then_some(markers.len()),
        Edge::Last if !text => return (!markers.is_empty()).then_some(markers.len()),
        _ => {}
    }
    // The ranges that start here and are open, by the first one's place.
    let mut open: Vec<((String, String), usize)> = Vec::new();
    let (mut place, mut closed) = (None, false);
    for (i, &m) in markers.iter().enumerate() {
        match range_end(m) {
            Some((range, false)) => {
                open.push((range, i));
                closed = false;
            }
            Some((range, true)) => {
                let known = open.iter().position(|(r, _)| *r == range);
                if let Some(at) = known {
                    open.remove(at);
                }
                closed = known.is_none() && (edge != Edge::Before || open.is_empty());
                if closed {
                    place = Some(i + 1);
                }
            }
            // The mark of the comment that ended just before it.
            None if closed && is_comment_mark(m) => place = Some(i + 1),
            None => {}
        }
    }
    match (place, open.first()) {
        (None, Some((_, first))) if edge == Edge::Before => Some(*first),
        (place, _) => place,
    }
}

/// among is the place edge gives new text at (parent, before) among the
/// markers there, in the same parent.
fn among(parent: Node, before: Option<Node>, edge: Edge) -> Option<(Node, Option<Node>)> {
    let mut first = before;
    let mut prev = match before {
        Some(n) => prev_element(n),
        None => last_element(parent),
    };
    while let Some(n) = prev.filter(|n| at_point(*n)) {
        first = Some(n);
        prev = prev_element(n);
    }
    let markers: Vec<Node> = std::iter::successors(first, |n| next_element(*n))
        .take_while(|n| at_point(*n))
        .collect();
    let next = match markers.last() {
        Some(last) => next_element(*last),
        None => first,
    };
    let place = slot(&markers, edge, next.is_some())?;
    Some((parent, markers.get(place).copied().or(next)))
}

/// beside_markers moves the place (parent, before) of new text in paragraph p
/// to where edge says it goes among the markers there. A wrapper the place is
/// at the edge of is left for the markers beside it, but not stay.
pub(crate) fn beside_markers(
    p: Node,
    (parent, before): (Node, Option<Node>),
    stay: Option<Node>,
    edge: Edge,
) -> (Node, Option<Node>) {
    let (mut w, mut at) = (parent, before);
    loop {
        if let Some(place) = among(w, at, edge) {
            return place;
        }
        if w == p || Some(w) == stay || edge == Edge::Joined {
            return (parent, before);
        }
        let after = at.is_none_or(|n| textless(n) && edge_in(n, true));
        let first = match at {
            Some(n) => edge_in(n, false),
            None => w.elements_seq().all(textless),
        };
        let Some(up) = w.parent().filter(|_| after || first) else {
            return (parent, before);
        };
        at = if after { next_element(w) } else { Some(w) };
        w = up;
    }
}
