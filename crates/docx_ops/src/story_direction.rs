use crate::*;
use docx_model::{child_w, is_rev_del, is_w};
use ooxml_tree::Node;

/// maxLostDirections is how many paragraphs a lost-direction hazard names.
const MAX_LOST_DIRECTIONS: usize = 10;

/// lostDirection is the lost-direction hazard of op writing the story
/// root of part anew: the paragraphs of root whose current content sets a
/// text direction (paragraphDirection), which the new ones do not have.
/// None when none does.
pub(crate) fn lost_direction(op: &str, part: &str, root: Node) -> Option<Hazard> {
    let (mut lost, mut n) = (Vec::new(), 0);
    root.walk(&mut |p| {
        if !is_w(p, "p") {
            return !is_rev_del(p);
        }
        n += 1;
        let set = paragraph_direction(p);
        if !set.is_empty() {
            lost.push(format!("paragraph {n} ({})", set.join(", ")));
        }
        false
    });
    if lost.is_empty() {
        return None;
    }
    if lost.len() > MAX_LOST_DIRECTIONS {
        let more = lost.len() - MAX_LOST_DIRECTIONS;
        lost.truncate(MAX_LOST_DIRECTIONS);
        lost.push(format!("{more} more"));
    }
    Some(Hazard {
        kind: "lost-direction".into(),
        id: part.into(),
        detail: format!(
            "{op} wrote the story anew, since the html does not pair with its paragraphs one by one; the text direction of these is not kept: {}",
            lost.join(", ")
        ),
    })
}

/// paragraphDirection names the elements that set a direction in
/// paragraph p's current content: its own w:bidi, w:rtl on a run, and
/// w:bdo and w:dir around one. Deleted text and the paragraphs of a text
/// box, which stay with their drawing, do not count.
fn paragraph_direction(p: Node) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |name: String| {
        if !out.contains(&name) {
            out.push(name);
        }
    };
    if child_w(p, "pPr").is_some_and(|ppr| child_w(ppr, "bidi").is_some()) {
        add("w:bidi".into());
    }
    p.walk(&mut |n| {
        if n == p {
            return true;
        }
        if is_w(n, "r") {
            if run_directed(Some(n)) {
                add("w:rtl".into());
            }
            let around = |n: Node| direction_of(n.parent());
            for d in std::iter::successors(around(n), |d| around(*d)) {
                add(format!("w:{}", d.local()));
            }
            return false;
        }
        !is_rev_del(n) && !is_w(n, "pPr")
    });
    out
}
