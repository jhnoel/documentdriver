use crate::*;
use ooxml_tree::Node;

/// placeFunc places new content seg in container before node before (nil:
/// at its end), as replaceContent's place does.
pub(crate) type PlaceFunc<'a> =
    dyn FnMut(Node, Option<Node>, &[docx_html::Atom]) -> std::result::Result<(), gostd::Error> + 'a;

/// placeBesideLinks places seg, new content going into paragraph p just
/// before tail (nil: at p's end), so that text the html links where a
/// hyperlink beside that place links goes into that hyperlink rather than
/// into a second one beside it (hrefs maps the part's relationship ids
/// to their targets):
///
///   - a hyperlink right after (kept content, direct mode) takes the atoms
///     linking to its target at seg's end, at its start;
///   - a hyperlink right before that holds live content (kept content, or
///     a kept piece), with nothing but deletions and markers between,
///     takes those at seg's start, at its end;
///   - otherwise, where the content right before tail is all deleted
///     (track mode: the old content stays as the author's deletion), each
///     hyperlink there holding nothing live takes, in document order, the
///     first run of atoms linking to its target that follows what the
///     hyperlinks before it took, at its end, and the atoms before that
///     run go just before it: with nothing live between, every atom
///     reads in its place, and rejecting gives the old links back.
///
/// The rest goes before tail.
pub(crate) fn place_beside_links(
    place: &mut PlaceFunc<'_>,
    p: Node,
    tail: impl Into<Option<Node>>,
    seg: &[docx_html::Atom],
    hrefs: &std::collections::BTreeMap<String, String>,
) -> std::result::Result<(), gostd::Error> {
    let tail = tail.into();
    if seg.is_empty() {
        return Ok(());
    }
    let mut seg = seg.to_vec();
    if let Some(tail) = tail.filter(|tail| docx_model::is_w(*tail, "hyperlink")) {
        let (rest, linked) = split_linked(&seg, &docx_view::hyperlink_href(tail, hrefs), true);
        seg = rest;
        place(tail, tail.first_element(), &linked)?;
    }
    let mut prev = match tail {
        Some(tail) => tail.prev_sibling(),
        None => p.last_child(),
    };
    while let Some(n) = prev.filter(|n| !docx_model::is_element(*n)) {
        prev = n.prev_sibling();
    }
    if let Some(hl) = live_link_before(prev) {
        let (linked, rest) = split_linked(&seg, &docx_view::hyperlink_href(hl, hrefs), false);
        place(hl, None, &linked)?;
        return place(p, tail, &rest);
    }
    let mut from = 0;
    for hl in dead_links(prev) {
        let href = docx_view::hyperlink_href(hl, hrefs);
        let start = from
            + seg[from..]
                .iter()
                .take_while(|a| !links_to(a, &href))
                .count();
        let end = start
            + seg[start..]
                .iter()
                .take_while(|a| links_to(a, &href))
                .count();
        if start == end {
            continue;
        }
        place(p, Some(hl), &seg[from..start])?;
        place(hl, None, &unlinked(&seg[start..end], &href))?;
        from = end;
    }
    place(p, tail, &seg[from..])
}

/// deadLinks returns, in document order, the hyperlinks holding nothing
/// live among last and the elements before it that hold no live content
/// (deletions, markers, such hyperlinks), up to the first that does.
pub(crate) fn dead_links(last: Option<Node>) -> Vec<Node> {
    let mut out = Vec::new();
    let mut n = last;
    while let Some(at) = n {
        if !docx_model::is_rev_del(at)
            && docx_model::classify(at) != docx_model::LeafKind::KindMarker
        {
            if !docx_model::is_w(at, "hyperlink") || holds_live(at) {
                break;
            }
            out.push(at);
        }
        n = docx_model::prev_element(at);
    }
    out.reverse();
    out
}

/// linksTo reports whether new atom a is text the html links to href
/// (outside a field), as splitLinked takes it into a hyperlink.
pub(crate) fn links_to(a: &docx_html::Atom, href: &str) -> bool {
    a.link.ok && a.link.v == href && !a.field.ok
}

/// holdsLive reports whether hyperlink hl holds content that is not
/// deleted: any child element but a deletion or a marker.
pub(crate) fn holds_live(hl: Node) -> bool {
    hl.elements_seq().any(|c| {
        !docx_model::is_rev_del(c) && docx_model::classify(c) != docx_model::LeafKind::KindMarker
    })
}

/// liveLinkBefore returns the hyperlink holding live content (holdsLive)
/// that is last, or that comes right before last past deletions and
/// markers only (the old content after the link, deleted: new content
/// that follows the link's kept content still continues it), or that
/// ends a smart tag or custom XML there; nil for none.
pub(crate) fn live_link_before(last: Option<Node>) -> Option<Node> {
    let mut n = last;
    while let Some(at) = n {
        if docx_model::is_w(at, "hyperlink") {
            return holds_live(at).then_some(at);
        }
        if docx_model::is_w(at, "smartTag") || docx_model::is_w(at, "customXml") {
            // A link at the end of a smart tag or custom XML (the tree's
            // depth is the tokenizer's, capped).
            n = at.last_child();
            while let Some(c) = n.filter(|c| !docx_model::is_element(*c)) {
                n = c.prev_sibling();
            }
            continue;
        }
        if !docx_model::is_rev_del(at)
            && docx_model::classify(at) != docx_model::LeafKind::KindMarker
        {
            return None;
        }
        n = docx_model::prev_element(at);
    }
    None
}
