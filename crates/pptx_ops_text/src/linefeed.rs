use crate::*;
use ooxml_tree::Node;

/// spaced returns want, an html to be written over body (None for none),
/// with each line feed in its text a space: in HTML a line feed is white
/// space, and <br> the line break. A body whose text holds line feeds shows
/// them as they are, so there want keeps its own: an edit of one word must
/// not join the lines around it.
pub(crate) fn spaced(body: Option<Node>, mut want: Body) -> Body {
    if !holds_line_feed(&want) || body.is_some_and(|b| holds_line_feed(&read_body(b))) {
        return want;
    }
    for r in want.paras.iter_mut().flat_map(|p| &mut p.runs) {
        r.text = r.text.replace('\n', " ");
    }
    want
}

/// holdsLineFeed reports whether the text of a run of b holds a line feed.
fn holds_line_feed(b: &Body) -> bool {
    b.paras
        .iter()
        .flat_map(|p| &p.runs)
        .any(|r| r.text.contains('\n'))
}
