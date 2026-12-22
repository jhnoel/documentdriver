use crate::*;
use ooxml_tree::Node;

/// firstCharacterRange returns where the text replacing the isolated
/// span s of para goes (rulings B8: it takes the place of the first
/// selected character): the all-view end of the selected characters from
/// the first on that share its hyperlink, and that hyperlink (nil when
/// the first character is in none). A selection starting before a link
/// puts the new text before the link; one starting in a link puts it in
/// the link, after the link's deleted characters. Characters already
/// deleted are passed over in finding the first. With no live character
/// in s, it is s's end and no link.
pub(crate) fn first_character_range(
    para: &docx_span::Para,
    s: docx_span::Span,
) -> (i64, Option<Node>) {
    let mut end = s.end;
    let mut link = None;
    let mut first = true;
    for g in &para.segs {
        if g.start == g.end || g.start < s.start || g.end > s.end {
            continue;
        }
        let within = enclosing_w(g.leaf, para.node, "hyperlink");
        if first {
            if g.wrap == docx_model::RevWrap::WrapDel {
                continue;
            }
            (first, link, end) = (false, within, g.end);
            continue;
        }
        if within != link {
            break;
        }
        end = g.end;
    }
    (end, link)
}
