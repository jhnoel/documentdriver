use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// keptLinks maps the address of each piece atoms send back to the link
/// the html gives it (unset for none).
pub(crate) fn kept_links(
    atoms: &[docx_html::Atom],
) -> std::collections::BTreeMap<String, docx_html::Opt<String>> {
    atoms
        .iter()
        .filter(|a| is_kept(a))
        .filter_map(|a| Some((a.atom_object.as_ref()?.ref_.clone(), a.link.clone())))
        .collect()
}

/// relinkKept puts kept piece k of paragraph p (through h) in the link
/// the html gives it (want, unset for none) when the hyperlink it lies in
/// says otherwise: out of that hyperlink (unlinkKept), then, for a link,
/// into the hyperlink to want right before it or right after it
/// (linkKept), or into a new one. The piece's own nodes stay as they are;
/// only the hyperlink around them changes. before and after are the new
/// content the html has on either side of the piece; hrefs maps the
/// part's relationship ids to their targets, and opt writes a new
/// hyperlink as build.Inline does. A piece whose nodes do not sit
/// directly in the hyperlink or the paragraph cannot be moved and is
/// refused.
#[allow(clippy::too_many_arguments)]
pub(crate) fn relink_kept(
    h: &Rc<ooxml_edit::Handle>,
    rev: &docx_revise::Reviser,
    p: Node,
    k: &Kept,
    want: &docx_html::Opt<String>,
    before: &[docx_html::Atom],
    after: &[docx_html::Atom],
    hrefs: &std::collections::BTreeMap<String, String>,
    opt: &docx_build::Options,
) -> std::result::Result<(), gostd::Error> {
    let first = k.nodes[0];
    let hl = enclosing_link(p, first);
    if !link_differs(hl, want, hrefs) {
        return Ok(());
    }
    let fixed = || {
        reject(
            "operation_failed",
            "html",
            format!(
                "{} sits inside a hyperlink or another wrapper and cannot be moved out of its place",
                k.ref_
            ),
        )
    };
    let parent = first.parent();
    if k.nodes[1..].iter().any(|n| n.parent() != parent) {
        return Err(fixed());
    }
    if let Some(hl) = hl {
        if parent != Some(hl) || hl.parent() != Some(p) {
            return Err(fixed());
        }
        unlink_kept(h, rev, hl, &k.nodes)?;
    }
    if !want.ok {
        return Ok(());
    }
    if first.parent() != Some(p) {
        return Err(reject(
            "operation_failed",
            "html",
            format!(
                "{} sits inside a wrapper and cannot be put in a link",
                k.ref_
            ),
        ));
    }
    link_kept(h, p, &k.nodes, &want.v, before, after, hrefs, opt)
}

/// movesLink reports whether the html puts any of the pieces sent (by
/// address) of paragraph p in a link other than the one read shows it in
/// (want: the link the html gives each; hrefs: the part's link targets),
/// out of a link or into one.
pub(crate) fn moves_link(
    p: Node,
    sent: &[String],
    pieces: &std::collections::BTreeMap<String, Kept>,
    want: &std::collections::BTreeMap<String, docx_html::Opt<String>>,
    hrefs: &std::collections::BTreeMap<String, String>,
) -> bool {
    let none = docx_html::Opt::default();
    sent.iter().any(|ref_| {
        let first = pieces.get(ref_).and_then(|k| k.nodes.first());
        first.is_some_and(|n| {
            link_differs(
                enclosing_link(p, *n),
                want.get(ref_).unwrap_or(&none),
                hrefs,
            )
        })
    })
}

/// linkDiffers reports whether a piece in hyperlink hl (nil: in none)
/// is not in the link want (unset: none) the html gives it; hrefs maps
/// the part's relationship ids to their targets.
pub(crate) fn link_differs(
    hl: impl Into<Option<Node>>,
    want: &docx_html::Opt<String>,
    hrefs: &std::collections::BTreeMap<String, String>,
) -> bool {
    match hl.into() {
        None => want.ok,
        Some(hl) => !want.ok || docx_view::hyperlink_href(hl, hrefs) != want.v,
    }
}

/// enclosingLink is the innermost hyperlink of paragraph p that holds n;
/// nil for none.
pub(crate) fn enclosing_link(p: Node, n: Node) -> Option<Node> {
    enclosing_w(n, p, "hyperlink")
}

/// unlinkKept takes nodes, children of hyperlink hl in order, out of it:
/// hl is split around them (each half keeps hl's attributes and the
/// content on its side, deleted content included, so rejecting leaves
/// the text in its place) and the hyperlink left holding only them is
/// replaced by them. The half after them is recorded with rev, so it goes
/// if settling the deletions leaves it empty, as hl does.
pub(crate) fn unlink_kept(
    h: &Rc<ooxml_edit::Handle>,
    rev: &docx_revise::Reviser,
    hl: Node,
    nodes: &[Node],
) -> std::result::Result<(), gostd::Error> {
    let kids = hl.children();
    let index = |n: Option<&Node>| kids.iter().position(|k| Some(k) == n);
    let (Some(i), Some(j)) = (index(nodes.first()), index(nodes.last())) else {
        return Ok(());
    };
    if j < i {
        return Ok(());
    }
    if kids[j + 1..].iter().any(|n| docx_model::is_element(*n)) {
        let right = h.split_at(hl, j as i64 + 1, None)?;
        rev.note_link(h, right);
    }
    let mut w = hl;
    if kids[..i].iter().any(|n| docx_model::is_element(*n)) {
        w = h.split_at(hl, i as i64, None)?;
    }
    h.unwrap(w)
}

/// errInLink refuses new content the html does not have in a link, between
/// two kept pieces one wrapper inside that link holds.
pub(crate) fn err_in_link() -> gostd::Error {
    reject(
        "operation_failed",
        "html",
        "the html takes the text between two kept pieces out of the hyperlink they are in, and a wrapper inside the hyperlink holds both: keep the text in the link",
    )
}

/// linksOnly reports whether every atom of seg links to href.
pub(crate) fn links_only(seg: &[docx_html::Atom], href: &str) -> bool {
    seg.iter().all(|a| links_to(a, href))
}

/// cutLink splits hyperlink hl (through h) before its child at and puts
/// seg, new content that is not in the link, between the halves. A
/// hyperlink's extent has no revision form, so a tracked cut is refused.
/// It returns the second half, which holds at and what follows it.
pub(crate) fn cut_link(
    env: &Env,
    h: &Rc<ooxml_edit::Handle>,
    place: &mut PlaceFunc<'_>,
    hl: Node,
    at: Node,
    seg: &[docx_html::Atom],
    hrefs: &std::collections::BTreeMap<String, String>,
) -> std::result::Result<Node, gostd::Error> {
    if env.mode.0 == MODE_TRACK {
        return Err(reject(
            "refused_in_mode",
            "html",
            "text cannot be put between two parts of a link as a tracked change unless it is in the link; use change_mode direct",
        ));
    }
    let before = hl.children().iter().take_while(|&&c| c != at).count();
    let right = h.split_at(hl, before as i64, None)?;
    if let Some(parent) = hl.parent() {
        place_beside_links(place, parent, right, seg, hrefs)?;
    }
    Ok(right)
}

/// linkKept puts nodes, children of paragraph p in order, into a
/// hyperlink to href: at the end of the hyperlink to href right before
/// them when the new content between (before) all links to href, or at
/// the start of the one right after them when no new content comes
/// between (after is empty), each past deletions and markers, which go
/// into it too, so the order stays; otherwise into a new hyperlink put
/// where they are.
#[allow(clippy::too_many_arguments)]
pub(crate) fn link_kept(
    h: &Rc<ooxml_edit::Handle>,
    p: Node,
    nodes: &[Node],
    href: &str,
    before: &[docx_html::Atom],
    after: &[docx_html::Atom],
    hrefs: &std::collections::BTreeMap<String, String>,
    opt: &docx_build::Options,
) -> std::result::Result<(), gostd::Error> {
    let (first, last) = (nodes[0], nodes[nodes.len() - 1]);
    if before.iter().all(|a| links_to(a, href))
        && let Some(hl) = link_beside(
            p,
            docx_model::prev_element(first),
            href,
            hrefs,
            docx_model::prev_element,
        )
    {
        return move_range(h, hl, docx_model::next_element(hl), Some(last), false);
    }
    if after.is_empty()
        && let Some(hl) = link_beside(
            p,
            docx_model::next_element(last),
            href,
            hrefs,
            docx_model::next_element,
        )
    {
        return move_range(h, hl, Some(first), docx_model::prev_element(hl), true);
    }
    let hl = docx_build::hyperlink(h, p, first, href, opt)
        .map_err(|err| build_rejection(&err, "html"))?;
    move_range(h, hl, Some(first), Some(last), false)
}

/// linkBeside returns the hyperlink to href, a child of p, that n is or
/// that comes after deletions and markers stepping from n with step; nil
/// for none.
pub(crate) fn link_beside(
    p: Node,
    mut n: Option<Node>,
    href: &str,
    hrefs: &std::collections::BTreeMap<String, String>,
    step: fn(Node) -> Option<Node>,
) -> Option<Node> {
    while let Some(at) = n {
        if !docx_model::is_rev_del(at)
            && docx_model::classify(at) != docx_model::LeafKind::KindMarker
        {
            let found = docx_model::is_w(at, "hyperlink")
                && at.parent() == Some(p)
                && docx_view::hyperlink_href(at, hrefs) == href;
            return found.then_some(at);
        }
        n = step(at);
    }
    None
}

/// moveRange moves the sibling elements from first to last inclusive
/// into hl, in order: at its start (front) or at its end.
pub(crate) fn move_range(
    h: &ooxml_edit::Handle,
    hl: Node,
    first: Option<Node>,
    last: Option<Node>,
    front: bool,
) -> std::result::Result<(), gostd::Error> {
    let mut els = Vec::new();
    let mut n = first;
    while let Some(at) = n {
        els.push(at);
        if n == last {
            break;
        }
        n = docx_model::next_element(at);
    }
    if front {
        return els.iter().rev().try_for_each(|n| h.prepend(hl, *n));
    }
    els.iter().try_for_each(|n| h.append(hl, *n))
}
