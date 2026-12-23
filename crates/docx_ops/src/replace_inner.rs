use crate::*;
use docx_html::AtomKind;
use ooxml_tree::Node;

/// unitNode is the node that holds existing unit u: its text leaf, its
/// run, or a placeholder's or equation's own element (nil for new
/// content).
pub(crate) fn unit_node(u: &Unit) -> Option<Node> {
    u.leaf.or(u.ctx.run).or(u.ctx.at)
}

/// keepsIdentity reports whether n is an inline wrapper that a change
/// inside it keeps, writing the change inside it: a hyperlink, a smart
/// tag, custom XML or a direction wrapper around runs. A simple field is
/// not one: a change inside its result is a change of the field.
pub(crate) fn keeps_identity(n: Node) -> bool {
    ["hyperlink", "smartTag", "customXml"]
        .iter()
        .any(|local| docx_model::is_w(n, local))
        || sets_direction(n)
}

/// within reports whether n lies inside c (or is c).
pub(crate) fn within(n: impl Into<Option<Node>>, c: Node) -> bool {
    let mut n = n.into();
    while let Some(a) = n {
        if a == c {
            return true;
        }
        n = a.parent();
    }
    false
}

/// inner is where paragraph.replace (either mode) writes a change that lies
/// wholly inside an inline wrapper of the paragraph (innerContainer).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Inner {
    /// c is the innermost wrapper that holds the change.
    pub(crate) c: Option<Node>,
    /// link is the href of the hyperlink c is or lies in (unset for
    /// none): the new content goes in without it.
    pub(crate) link: docx_html::Opt<String>,
}

/// innerContainer finds the innermost inline wrapper of paragraph p that
/// keeps its identity (keepsIdentity, every wrapper between it and p
/// too) and holds the whole change: the existing units between the kept
/// start kpre and end ksuf of old, or the two units around the place of
/// a pure insertion; an insertion they do not share a wrapper around goes
/// into the direction wrapper of the text before it, else after it
/// (directionBeside). The new units of the change must be text, tabs and
/// breaks outside any field, linked where the wrapper is (inside a
/// hyperlink) so they can go into it as they are; the old ones of the
/// change outside a field. False when there is no such wrapper: the
/// change is written beside the paragraph's children.
pub(crate) fn inner_container(
    p: Node,
    old: &[Unit],
    news: &[Unit],
    kpre: i64,
    ksuf: i64,
) -> Option<Inner> {
    let (a, b) = (kpre as usize, old.len() - ksuf as usize);
    let change = &old[a..b];
    let near = old.get(a).or(old.last())?;
    let (near, beside, refs) = if a < b {
        (near, None, change)
    } else {
        let refs = &old[a.saturating_sub(1)..(b + 1).min(old.len())];
        let near = &refs[0];
        let linked = news[a..news.len() - ksuf as usize]
            .iter()
            .all(|u| u.ctx.link == near.ctx.link);
        // The paragraph's own end is no place inside a wrapper but one
        // that gives the text there its direction.
        let shared = if a == 0 || b == old.len() { &[] } else { refs };
        (near, direction_beside(p, unit_node(near), linked), shared)
    };
    let c = shared_wrapper(p, refs)
        .filter(|w| !beside.is_some_and(|d| within(d, *w)))
        .or(beside)?;
    let mut link = docx_html::Opt::default();
    if std::iter::successors(Some(c), |n| n.parent())
        .take_while(|n| *n != p)
        .any(|n| docx_model::is_w(n, "hyperlink"))
    {
        link = near.ctx.link.clone();
    }
    let fits = |u: &Unit| !u.ctx.field.ok && (!link.ok || u.ctx.link == link);
    if !change.iter().all(fits) {
        return None;
    }
    for u in &news[a..news.len() - ksuf as usize] {
        if !matches!(
            u.kind,
            Some(AtomKind::AtomChar | AtomKind::AtomTab | AtomKind::AtomBr)
        ) || !fits(u)
        {
            return None;
        }
    }
    Some(Inner { c: Some(c), link })
}

/// sharedWrapper is the innermost wrapper of paragraph p that holds all
/// of refs and keeps its identity (keepsIdentity), as every wrapper
/// between it and p does; None for none.
fn shared_wrapper(p: Node, refs: &[Unit]) -> Option<Node> {
    let first = unit_node(refs.first()?)?;
    // The wrappers from p down to the first unit, outermost first, as
    // far as they keep their identity.
    let chain: Vec<Node> = std::iter::successors(first.parent(), |n| n.parent())
        .take_while(|n| *n != p)
        .collect();
    let mut c = None;
    for w in chain.into_iter().rev() {
        if !keeps_identity(w)
            || !refs
                .iter()
                .all(|u| unit_node(u).is_some_and(|n| within(n, w)))
        {
            break;
        }
        c = Some(w);
    }
    c
}

/// keptEndsDeep is keptEnds over the children of c (the paragraph, or a
/// wrapper in it) that hold the existing units old[s0:s1], given the
/// paragraph's common start pre and end suf: it keeps the children
/// wholly in either, and where the change begins (or ends) inside a
/// wrapper that keeps its identity (keepsIdentity) and holds none of the
/// common end (start), it keeps that wrapper's unchanged children the
/// same way, so a change across a link's end keeps the link and its
/// unchanged runs. It returns how many units of old[s0:s1] each kept end
/// covers.
pub(crate) fn kept_ends_deep(
    c: Node,
    old: &[Unit],
    s0: i64,
    s1: i64,
    pre: i64,
    suf: i64,
    keep: &mut std::collections::HashMap<Node, bool>,
) -> (i64, i64) {
    let n = s1 - s0;
    let tops: Vec<Option<Node>> = old[s0 as usize..s1 as usize]
        .iter()
        .map(|u| top_child(c, unit_node(u)))
        .collect();
    let lp = (pre - s0).max(0).min(n);
    let ls = (suf - (old.len() as i64 - s1)).max(0).min(n);
    let (mut keep_pre, mut keep_suf) = kept_ends(c, &tops, lp, ls, keep);
    // span is the local range of the units of child w of c.
    let span = |i: i64| {
        let i = i as usize;
        let a = tops[..i]
            .iter()
            .rposition(|t| *t != tops[i])
            .map_or(0, |a| a + 1);
        let b = tops[i..]
            .iter()
            .position(|t| *t != tops[i])
            .map_or(tops.len(), |b| i + b);
        (a as i64, b as i64)
    };
    if keep_pre < lp
        && keep_pre < n - keep_suf
        && let Some(w) = tops[keep_pre as usize].filter(|w| keeps_identity(*w))
    {
        let (a, b) = span(keep_pre);
        if a == keep_pre && b <= n - ls {
            keep_pre += kept_ends_deep(w, old, s0 + a, s0 + b, pre, 0, keep).0;
        }
    }
    if keep_suf < ls
        && n - keep_suf > keep_pre
        && let Some(w) = tops[(n - keep_suf - 1) as usize].filter(|w| keeps_identity(*w))
    {
        let (a, b) = span(n - keep_suf - 1);
        if b == n - keep_suf && a >= lp {
            keep_suf += kept_ends_deep(w, old, s0 + a, s0 + b, 0, suf, keep).1;
        }
    }
    (keep_pre, keep_suf)
}

/// keptEndsInner keeps, for a change that lies inside wrapper c of
/// paragraph p (innerContainer), every child of p and of each wrapper on
/// the way down to c but the one leading to c, and of c the children
/// wholly in the common start (the first pre units of old) or end (the
/// last suf); it returns how many units each kept end covers and the
/// first kept child of c after the change (nil for c's end).
pub(crate) fn kept_ends_inner(
    p: Node,
    c: Node,
    old: &[Unit],
    pre: i64,
    suf: i64,
    keep: &mut std::collections::HashMap<Node, bool>,
) -> (i64, i64, Option<Node>) {
    let mut w = c;
    while let Some(parent) = w.parent().filter(|_| w != p) {
        for s in parent.elements_seq().filter(|s| *s != w) {
            keep.insert(s, true);
        }
        w = parent;
    }
    let (mut cs, mut ce) = (-1, -1);
    let mut tops = Vec::new();
    for (i, u) in old.iter().enumerate() {
        let Some(n) = unit_node(u).filter(|n| within(*n, c)) else {
            continue;
        };
        if cs < 0 {
            cs = i as i64;
        }
        ce = i as i64 + 1;
        tops.push(top_child(c, n));
    }
    let n_o = old.len() as i64;
    let (in_pre, in_suf) = kept_ends(c, &tops, pre - cs, suf - (n_o - ce), keep);
    let before = if in_suf > 0 {
        tops[tops.len() - in_suf as usize]
    } else {
        None
    };
    (cs + in_pre, n_o - ce + in_suf, before)
}
