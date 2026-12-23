use crate::*;
use docx_model::{LeafKind, RevWrap, View};
use ooxml_tree::Node;
use std::iter::Peekable;
use std::slice::Iter;

// Why text.replace refuses to replace a match find reports
// (not_replaceable): what it refuses in a tracked replacement of the whole
// match. Direct mode also refuses text in a tracked change or a comment
// range. A blocking structure gives comment, content_control, drawing,
// field or note (refused_label).
/// The match touches a ruby's text.
pub const REFUSED_RUBY: &str = "ruby";
/// The match lies on both sides of an edge of a text direction.
pub const REFUSED_DIRECTION: &str = "direction";
/// The match touches content stored in several forms.
pub const REFUSED_ALTERNATE_CONTENT: &str = "alternate_content";
/// The match touches content no operation edits.
pub const REFUSED_UNREADABLE: &str = "unreadable";

/// refused_label is the reason a blocking structure with the label
/// (blocker_label) gives.
fn refused_label(label: &'static str) -> &'static str {
    match label {
        "structured document tag" => "content_control",
        label => label, // comment, drawing, field, note
    }
}

/// Range is a range of characters of a paragraph's all view.
type Range = (i64, i64);

/// Rule says which selections something in a paragraph stops.
#[derive(Clone, Copy)]
enum Rule {
    /// Those over its place, a point, with a character on each side.
    Point,
    /// Those with one of its characters.
    Touch,
    /// Those with some of its characters, not all.
    Part,
    /// Those with one of its characters, unless they lie in it and leave
    /// some of it out: text inside it is edited there.
    Edge,
    /// Those that cut the run that is its range before the run properties,
    /// which stand at this place behind other content.
    Order(i64),
}

/// Obstacle is something in a paragraph that stops selections: its range,
/// its rule, the reason it gives, and where text.replace looks for it among
/// its other refusals.
struct Obstacle {
    at: Range,
    rule: Rule,
    why: &'static str,
    rank: u8,
}

/// not_replaceable returns why text.replace refuses to replace one of the
/// matches in paragraph p's current text, ranges of its characters, left to
/// right and apart: the reason of the first it refuses, or None. It costs
/// one walk of the paragraph, however many matches there are.
pub fn not_replaceable(p: Node, matches: &[Range]) -> Option<&'static str> {
    let para = read(p);
    let spans = spans_of(&para, matches);
    let mut walk = Walk {
        p,
        segs: para.segs.iter().peekable(),
        off: 0,
        direction: None,
        found: Vec::new(),
    };
    for c in p.elements_seq() {
        walk.visit(c, None);
    }
    let first = walk
        .found
        .iter()
        .filter_map(|o| o.first_stopped(&spans).map(|i| (i, o.rank, o.why)));
    first.min().map(|(_, _, why)| why)
}

/// spans_of gives matches, ranges of para's current text, in its all view:
/// from the first character of each to its last.
fn spans_of(para: &Para, matches: &[Range]) -> Vec<Range> {
    let mut segs = para.shown_segs(View::Current);
    // The segment at hand: its place in the current text and the all view.
    let (mut from, mut to, mut start) = (0, 0, 0);
    let mut all = |i: i64| {
        while i >= to
            && let Some(g) = segs.next()
        {
            (from, to, start) = (to, to + g.end - g.start, g.start);
        }
        start + i - from
    };
    matches
        .iter()
        .map(|&(a, b)| (all(a), all(b - 1) + 1))
        .collect()
}

impl Obstacle {
    /// first_stopped returns the first of spans, in order and apart, that
    /// the obstacle stops.
    fn first_stopped(&self, spans: &[Range]) -> Option<usize> {
        let (a, b) = self.at;
        // Those that end after its start, the first of which begins before
        // its end when any has one of its characters.
        let i = spans.partition_point(|s| s.1 <= a);
        let stops = |i: &usize| spans.get(*i).is_some_and(|&s| self.stops(s));
        // Any but the first and the last over it lie inside it.
        let last = match self.rule {
            Rule::Edge => spans.partition_point(|s| s.0 < b).max(1) - 1,
            _ => i,
        };
        [i, last].into_iter().find(stops)
    }

    /// stops reports whether the obstacle stops selection (s, e).
    fn stops(&self, (s, e): Range) -> bool {
        let (a, b) = self.at;
        let touches = s < b && e > a;
        match self.rule {
            Rule::Point => s < a && a < e,
            Rule::Touch => touches,
            Rule::Part => touches && (s > a || e < b),
            Rule::Edge => touches && !(a <= s && e <= b && (s, e) != (a, b)),
            // The run is cut before a selection's first element or after
            // its last.
            Rule::Order(x) => a < s && s < x || e <= x && e < b,
        }
    }
}

/// Walk collects the obstacles of paragraph p: its segments still to come,
/// the all-view characters passed, and the direction wrapper of the current
/// text passed last.
struct Walk<'a> {
    p: Node,
    segs: Peekable<Iter<'a, docx_model::Segment>>,
    off: i64,
    direction: Option<Option<Node>>,
    found: Vec<Obstacle>,
}

impl Walk<'_> {
    /// add records an obstacle.
    fn add(&mut self, at: Range, rule: Rule, why: &'static str, rank: u8) {
        self.found.push(Obstacle {
            at,
            rule,
            why,
            rank,
        });
    }

    /// visit records what n and the content below it stop. direction is the
    /// innermost direction wrapper around n. The depth is a parsed tree's
    /// (tree::MAX_DEPTH).
    fn visit(&mut self, n: Node, direction: Option<Node>) {
        let start = self.off;
        if let Some(g) = self.segs.next_if(|g| g.leaf == n) {
            self.leaf(g, direction);
        } else if docx_model::classify(n) != LeafKind::KindProps {
            let turns = docx_model::is_w(n, "bdo") || docx_model::is_w(n, "dir");
            let direction = if turns { Some(n) } else { direction };
            // Where run properties behind other content of a run stand.
            let mut order = None;
            for (i, c) in n.elements_seq().enumerate() {
                if i > 0 && is_r_pr(c) {
                    order = Some(self.off);
                }
                self.visit(c, direction);
            }
            if let Some(x) = order {
                self.add((start, self.off), Rule::Order(x), REFUSED_UNREADABLE, 2);
            }
        }
        let at = (start, self.off);
        if docx_model::is_w(n, "ruby") {
            self.add(at, Rule::Touch, REFUSED_RUBY, 0);
        } else if docx_model::is_local(n, "AlternateContent") {
            self.add(at, Rule::Part, REFUSED_ALTERNATE_CONTENT, 2);
        } else if let Some(label) = blocker_label(n) {
            let rule = if at.0 == at.1 {
                Rule::Point
            } else {
                Rule::Edge
            };
            self.add(at, rule, refused_label(label), 3);
        } else if docx_model::classify(n) == LeafKind::KindUnknown
            // A branch of alternate content is not content of its own.
            && !n.parent().is_some_and(|p| docx_model::is_local(p, "AlternateContent"))
        {
            self.add(at, Rule::Touch, REFUSED_UNREADABLE, 2);
        }
    }

    /// leaf passes over segment g and records what a selection that cuts it,
    /// or lies over a change of direction before it, meets.
    fn leaf(&mut self, g: &docx_model::Segment, direction: Option<Node>) {
        self.off = g.end;
        let at = (g.start, g.end);
        if g.stray {
            self.add(at, Rule::Point, REFUSED_UNREADABLE, 1);
            return;
        }
        if g.start == g.end {
            return;
        }
        let whole = g.run.is_some() && g.leaf.parent() == g.run && g.leaf.text() == g.text;
        if g.end - g.start > 1 && !whole {
            self.add(at, Rule::Part, REFUSED_UNREADABLE, 2);
        }
        if g.wrap == RevWrap::WrapDel {
            return;
        }
        if in_alternate(g.leaf, self.p) {
            self.add(at, Rule::Touch, REFUSED_ALTERNATE_CONTENT, 4);
        }
        if self.direction.is_some_and(|d| d != direction) {
            self.add(at, Rule::Point, REFUSED_DIRECTION, 5);
        }
        self.direction = Some(direction);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::select::tests::one;

    /// Text inside a field is edited there: only a match over an edge of the
    /// field, or of all of it, is stopped, wherever it is among the matches.
    #[test]
    fn matches_at_a_field() {
        let run = |s: &str| format!("<w:r><w:t>{s}</w:t></w:r>");
        let (_x, p) = one(&format!(
            r#"<w:p>{}<w:fldSimple w:instr="PAGE">{}</w:fldSimple>{}</w:p>"#,
            run("abc"),
            run("defgh"),
            run("ij")
        ));
        for (matches, want) in [
            (&[(0, 1), (3, 4), (5, 6), (7, 8), (8, 10)][..], None),
            (&[(0, 1), (2, 4)], Some("field")),
            (&[(3, 4), (4, 5), (6, 7), (7, 9)], Some("field")),
            (&[(3, 8)], Some("field")),
            (&[], None),
        ] {
            assert_eq!(not_replaceable(p, matches), want, "{matches:?}");
        }
    }
}
