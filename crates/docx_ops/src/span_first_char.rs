use crate::*;
use ooxml_tree::Node;

/// firstCharacterRange returns where the text replacing the isolated
/// span s of para goes (rulings B8: it takes the place of the first
/// selected character): the all-view end of the selected characters from
/// the first on that share its hyperlink or direction wrapper, the
/// innermost, and that wrapper (nil when the first character is in
/// none). A selection starting before a link
/// puts the new text before the link; one starting in a link puts it in
/// the link, after the link's deleted characters. Characters already
/// deleted are passed over in finding the first. With no live character
/// in s, it is s's end and no link.
pub(crate) fn first_character_range(
    para: &docx_span::Para,
    s: docx_span::Span,
) -> (i64, Option<Node>) {
    let mut end = s.end;
    let mut stay = None;
    let mut first = true;
    for g in &para.segs {
        if g.start == g.end || g.start < s.start || g.end > s.end {
            continue;
        }
        let w = stay_in(g.leaf);
        if first {
            if g.wrap == docx_model::RevWrap::WrapDel {
                continue;
            }
            (first, stay, end) = (false, w, g.end);
            continue;
        }
        if w != stay {
            break;
        }
        end = g.end;
    }
    (end, stay)
}

/// stayIn is the innermost hyperlink or direction wrapper (setsDirection)
/// around n in its paragraph, which text that replaces n stays in, or
/// None.
fn stay_in(n: Node) -> Option<Node> {
    std::iter::successors(Some(n), |n| n.parent())
        .take_while(|n| !docx_model::is_w(*n, "p"))
        .find(|n| docx_model::is_w(*n, "hyperlink") || sets_direction(*n))
}

/// crossesDirection reports whether the current text of para in all-view
/// span s lies in more than one direction wrapper, or in one and outside
/// it: one new text cannot keep the direction of all of it.
pub(crate) fn crosses_direction(para: &docx_span::Para, s: docx_span::Span) -> bool {
    let mut wrappers = para
        .segs
        .iter()
        .filter(|g| {
            g.start != g.end
                && g.start >= s.start
                && g.end <= s.end
                && g.wrap != docx_model::RevWrap::WrapDel
        })
        .map(|g| direction_of(g.leaf));
    let first = wrappers.next();
    wrappers.any(|d| Some(d) != first)
}

/// besideDirection is the direction wrapper that text a replacement of
/// final-view characters [s, e) of para adds at a goes into: that of the
/// replaced text just before a, else just after it; None for none.
pub(crate) fn beside_direction(para: &docx_span::Para, a: i64, s: i64, e: i64) -> Option<Node> {
    let a = match a {
        _ if a > s => a - 1,
        _ if a >= e => return None,
        _ => a,
    };
    let at = para.offset(docx_model::View::Current, a)?;
    let seg = para.segs.iter().find(|g| g.start <= at && at < g.end)?;
    direction_of(seg.leaf)
}
