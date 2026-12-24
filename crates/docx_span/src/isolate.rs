use crate::*;
use docx_model::{LeafKind, Segment};
use gostd::errorf;
use ooxml_edit::Handle;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};

gostd::sentinel! {
    /// ErrAlternateContent is a span end inside an mc:AlternateContent:
    /// splitting its effective branch alone would make the branches
    /// disagree.
    pub fn err_alternate_content = "span: a span end falls inside an mc:AlternateContent"
}

gostd::sentinel! {
    /// ErrNestedLeaf is a span end inside a text leaf that is not a direct
    /// child of its run.
    pub fn err_nested_leaf = "span: a span end falls inside text nested below its run"
}

gostd::sentinel! {
    /// ErrUnknown is a span end inside an element the taxonomy does not
    /// name (model.KindUnknown): splitting below it would rewrite content
    /// the engine cannot vouch for, so it is preserved and the span
    /// refused.
    pub fn err_unknown = "span: a span end falls inside an element the engine does not know"
}

gostd::sentinel! {
    /// ErrRunOrder is a span end in a run whose w:rPr is not its first
    /// child, on the side the split would leave without it.
    pub fn err_run_order = "span: a span end splits a run whose properties follow its content"
}

// Isolation refusals are about the document, not the engine: an
// operation reports them as its own error (the span cannot be made whole
// elements without rewriting markup), and the document is unchanged.

/// An allocator of revision ids, when the caller has one.
pub type Ids<'a> = Option<&'a dyn Fn() -> std::result::Result<String, gostd::Error>>;

/// Isolated is a span whose ends are element boundaries.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Isolated {
    pub span: Span,
    /// Units are the maximal elements wholly inside the span, in document
    /// order: runs, wrappers (revision wrappers, hyperlinks, fields,
    /// content controls) whose content is all inside, paragraph-level
    /// objects, and the zero-width markers between the first and the last
    /// character (never those before the first or after the last, which
    /// stay outside). Units may have different parents where the span
    /// crosses a wrapper's edge. Empty for an empty span.
    pub units: Vec<Node>,
}

/// Isolate makes span s of paragraph s.Para whole elements: the run (and
/// text leaf) holding each end is split there, with its run properties
/// copied, through h, a handle on the paragraph (internal/docx/edit
/// Workspace.Target), which declares the change. An end between two run
/// children splits the run there; markers between the end's characters and
/// the next go to the outside. An empty span splits at its point and has no
/// units. Text, views and formatting are unchanged: every character keeps
/// its run properties and wrappers, and every marker its place.
///
/// ids, when given, allocates revision ids: a split run whose properties
/// record a pending format change (w:rPrChange) gives the copy in its new
/// half a fresh id, so the two records do not share one. Without it the
/// copy keeps the id.
pub fn isolate(h: &Handle, s: Span, ids: Ids) -> std::result::Result<Isolated, gostd::Error> {
    isolate_from(h, read(s.para), s, ids).map(|(iso, _)| iso)
}

/// isolate_from is isolate given para, the reading of the paragraph as it
/// stands, or of the part of it around s (Reading::window), and returns the
/// reading after it: a split changes only the segments of its run.
pub fn isolate_from(
    h: &Handle,
    mut para: Para,
    s: Span,
    ids: Ids,
) -> std::result::Result<(Isolated, Para), gostd::Error> {
    let n = para.len();
    if s.start < 0 || s.end < s.start || s.end > n {
        let e = err_range();
        return Err(errorf!(wrap e; "{e}: [{}, {}) of {n} characters", s.start, s.end));
    }
    // Every refusal is found before anything changes.
    mixed(&para, s)?;
    for dry in [true, false] {
        cut(h, ids, &mut para, s.end, true, dry)?;
        if !s.empty() {
            cut(h, ids, &mut para, s.start, false, dry)?;
        }
    }
    para.check();
    let units = if s.empty() {
        Vec::new()
    } else {
        units_of(&para, s)?
    };
    Ok((Isolated { span: s, units }, para))
}

/// cut makes all-view offset off a run boundary. end says which side is
/// the span's inside: the characters before off (an end) or after it (a
/// start); markers at off go to the other side. para is the paragraph as
/// it stands, and is kept so. With dry set it only checks that the split is
/// possible.
pub(crate) fn cut(
    h: &Handle,
    ids: Ids,
    para: &mut Para,
    off: i64,
    end: bool,
    dry: bool,
) -> std::result::Result<(), gostd::Error> {
    let segs = &para.segs;
    if let Some(i) = segs.iter().position(|s| s.start < off && off < s.end) {
        return split_inside(h, ids, para, i, off, dry);
    }
    let before = segs.iter().rposition(|s| s.start < s.end && s.end == off);
    let after = segs.iter().position(|s| s.start < s.end && s.start == off);
    match (before, after) {
        (Some(i), _) if end => split_around(h, ids, para, i, true, dry),
        (_, Some(i)) => split_around(h, ids, para, i, false, dry),
        (Some(i), None) => split_around(h, ids, para, i, true, dry),
        (None, None) => Ok(()),
    }
}

/// take_run gives the segments from index from on that lie in right, the new
/// second half of run, their new run.
fn take_run(segs: &mut [Segment], from: usize, run: Node, right: Node) {
    for s in segs[from..]
        .iter_mut()
        .take_while(|s| docx_model::within(s.leaf, right))
    {
        if s.run == Some(run) {
            s.run = Some(right);
        }
    }
}

/// isRPr reports whether n is a run properties element.
pub(crate) fn is_r_pr(n: Node) -> bool {
    docx_model::is_w(n, "rPr")
}

/// splittable checks that splitting run before its child first rewrites
/// only known content: no element the taxonomy does not name encloses the
/// run (below the paragraph), and the run's properties, if any, come before
/// first so both halves keep them.
pub(crate) fn splittable(
    run: Node,
    p: Node,
    first: Option<Node>,
) -> std::result::Result<(), gostd::Error> {
    if in_alternate(run, p) {
        return Err(err_alternate_content());
    }
    if above(run, p).any(|a| docx_model::classify(a) == LeafKind::KindUnknown) {
        return Err(err_unknown());
    }
    if std::iter::successors(first, |c| c.next_sibling()).any(is_r_pr) {
        return Err(err_run_order());
    }
    Ok(())
}

/// split_run splits run before its child first, both halves with its
/// properties, and returns the second half.
fn split_run(
    h: &Handle,
    ids: Ids,
    para: &mut Para,
    run: Node,
    first: Option<Node>,
) -> std::result::Result<Node, gostd::Error> {
    if para.split.as_ref().is_none_or(|(r, _)| *r != run) {
        let props = run.elements_seq().filter(|&c| is_r_pr(c)).collect();
        para.split = Some((run, props));
    }
    let props = para.split.as_ref().map_or(&[][..], |(_, props)| props);
    let right = h.split_before(run, first, props)?;
    renumber_copy(h, ids, right)?;
    Ok(right)
}

/// runChild returns the child of run that holds leaf.
pub(crate) fn run_child(run: Node, leaf: Node) -> Option<Node> {
    std::iter::successors(Some(leaf), |c| c.parent()).find(|c| c.parent() == Some(run))
}

/// above yields the ancestors of n below top, nearest first.
fn above(n: Node, top: Node) -> impl Iterator<Item = Node> {
    std::iter::successors(n.parent(), |a| a.parent()).take_while(move |&a| a != top)
}

/// inAlternate reports whether an mc:AlternateContent lies on the path
/// from n up to (not including) top.
pub fn in_alternate(n: Node, top: Node) -> bool {
    above(n, top).any(|a| docx_model::is_local(a, "AlternateContent"))
}

/// splitAround splits the run of para's segment seg right after the run child
/// holding it (after) or right before it, when the run holds other content on
/// that side. A leaf outside any run (an equation) is already a boundary.
pub(crate) fn split_around(
    h: &Handle,
    ids: Ids,
    para: &mut Para,
    seg: usize,
    after: bool,
    dry: bool,
) -> std::result::Result<(), gostd::Error> {
    let s = &para.segs[seg];
    let Some(run) = s.run else {
        return Ok(());
    };
    let Some(child) = run_child(run, s.leaf) else {
        return Ok(());
    };
    let step = |c: &Node| {
        if after {
            c.next_sibling()
        } else {
            c.prev_sibling()
        }
    };
    let mut rest = std::iter::successors(step(&child), step);
    if !rest.any(|c| docx_model::is_element(c) && !is_r_pr(c)) {
        return Ok(());
    }
    let first = if after {
        child.next_sibling()
    } else {
        Some(child)
    };
    splittable(run, para.node, first)?;
    if dry {
        return Ok(());
    }
    let right = split_run(h, ids, para, run, first)?;
    take_run(&mut para.segs, seg + usize::from(after), run, right);
    Ok(())
}

/// splitInside splits the text leaf of para's segment seg at all-view offset
/// off, then its run between the halves. A leaf outside a run is stray, with
/// no offsets (model.BuildSegments), or a one-character equation: never
/// split.
pub(crate) fn split_inside(
    h: &Handle,
    ids: Ids,
    para: &mut Para,
    seg: usize,
    off: i64,
    dry: bool,
) -> std::result::Result<(), gostd::Error> {
    let (p, s) = (para.node, &para.segs[seg]);
    if in_alternate(s.leaf, p) {
        return Err(err_alternate_content());
    }
    // Nested below the run, or text the read model normalises
    // differently (a CR in CDATA): no split point to trust.
    let Some(run) = s
        .run
        .filter(|&r| s.leaf.parent() == Some(r) && s.leaf.text() == s.text)
    else {
        return Err(err_nested_leaf());
    };
    // The run splits right after the leaf's left half.
    splittable(run, p, s.leaf.next_sibling())?;
    if dry {
        return Ok(());
    }
    let b: usize = s
        .text
        .chars()
        .take((off - s.start) as usize)
        .map(char::len_utf8)
        .sum();
    let leaf = s.leaf;
    let right = h.split_text(leaf, b as i64)?;
    for half in [leaf, right] {
        preserve_space(h, half)?;
    }
    let half = split_run(h, ids, para, run, Some(right))?;
    let shown = para.shown[seg];
    let left = &mut para.segs[seg];
    let rest = Segment {
        text: docx_model::text_content(right),
        leaf: right,
        start: off,
        ..left.clone()
    };
    (left.text, left.end) = (docx_model::text_content(leaf), off);
    para.segs.insert(seg + 1, rest);
    para.shown.insert(seg + 1, shown);
    take_run(&mut para.segs, seg + 1, run, half);
    Ok(())
}

/// PreserveSpace marks a text half whose text starts or ends with white
/// space xml:space="preserve", as Word needs to keep it.
pub fn preserve_space(h: &Handle, t: Node) -> std::result::Result<(), gostd::Error> {
    let s = t.text();
    if s.is_empty() || gostd::strings::trim_space(&s) == s {
        return Ok(());
    }
    if t.attr("xml:space").is_some_and(|v| v == "preserve") {
        return Ok(());
    }
    h.set_node_attr(t, "xml:space", "preserve")
}

/// mixed refuses a span that would cut an element the engine may not
/// split (an mc:AlternateContent or an unknown element) into an inside and
/// an outside part. Run splits create siblings, so this holds before and
/// after them.
pub(crate) fn mixed(p: &Para, s: Span) -> std::result::Result<(), gostd::Error> {
    if s.empty() {
        return Ok(());
    }
    // The elements a split may not cut that hold a character of the span, in
    // document order, and the refusal of each; most spans have none.
    let inside = |g: &Segment| g.start >= s.start && g.end <= s.end;
    let mut held: Vec<(Node, fn() -> gostd::Error)> = Vec::new();
    let mut seen = HashSet::new();
    for g in p.segs.iter().filter(|g| g.start != g.end && inside(g)) {
        for a in above(g.leaf, p.node) {
            let fault = if docx_model::is_local(a, "AlternateContent") || in_alternate(a, p.node) {
                err_alternate_content
            } else if docx_model::classify(a) == LeafKind::KindUnknown {
                err_unknown
            } else {
                continue;
            };
            if seen.insert(a) {
                held.push((a, fault));
            }
        }
    }
    if held.is_empty() {
        return Ok(());
    }
    let cut: HashSet<Node> = p
        .segs
        .iter()
        .filter(|g| g.start != g.end && !inside(g))
        .flat_map(|g| above(g.leaf, p.node))
        .collect();
    match held.into_iter().find(|(a, _)| cut.contains(a)) {
        Some((_, fault)) => Err(fault()),
        None => Ok(()),
    }
}

/// HoldsStray reports whether a stray segment of p (content read does not
/// show, model.ShownStray) stands between two characters of span s: a
/// text operation never takes it in (ruling B89).
pub fn holds_stray(p: &Para, s: Span) -> bool {
    p.segs
        .iter()
        .any(|g| g.stray && s.start < g.start && g.start < s.end)
}

/// Held is an element that holds a character of a span: its first and last
/// children that do, and whether it holds characters before the span and
/// after it too.
#[derive(Clone, Copy, Default)]
struct Held {
    kids: Option<(Node, Node)>,
    before: bool,
    after: bool,
}

/// collect_units appends to ents, in document order, the maximal elements in
/// n that are wholly inside the span, or hold no character (true). held has
/// each element that holds a character of the span, n among them. What stands
/// before the span's first character or after its last may be left out.
fn collect_units(
    n: Node,
    held: &HashMap<Node, Held>,
    ents: &mut Vec<(Node, bool)>,
) -> std::result::Result<(), gostd::Error> {
    let Some(Held {
        kids: Some((first, last)),
        before,
        after,
    }) = held.get(&n).copied()
    else {
        return Ok(());
    };
    // With characters before the span n holds its first one.
    let mut next = if before { Some(first) } else { n.first_child() };
    while let Some(c) = next {
        next = if after && c == last {
            None
        } else {
            c.next_sibling()
        };
        if !docx_model::is_element(c) {
            continue;
        }
        let kind = docx_model::classify(c);
        if kind == LeafKind::KindProps || kind == LeafKind::KindStory {
            continue;
        }
        match held.get(&c) {
            None => ents.push((c, true)),
            Some(h) if !h.before && !h.after => ents.push((c, false)),
            Some(_) if docx_model::is_local(c, "AlternateContent") => {
                return Err(err_alternate_content());
            }
            Some(_) if kind == LeafKind::KindUnknown => return Err(err_unknown()),
            Some(_) => collect_units(c, held, ents)?,
        }
    }
    Ok(())
}

/// unitsOf returns the maximal elements wholly inside span s of an isolated
/// paragraph.
pub(crate) fn units_of(p: &Para, s: Span) -> std::result::Result<Vec<Node>, gostd::Error> {
    let inside = |g: &Segment| g.start >= s.start && g.end <= s.end;
    let path = |g: &Segment| std::iter::successors(Some(g.leaf), |a| a.parent());
    // The elements on the way from the paragraph, it included, to a character
    // of the span. The span's characters are consecutive, so an element that
    // holds none of them and lies between two of them holds no character at
    // all.
    let mut held: HashMap<Node, Held> = HashMap::new();
    for g in p.segs.iter().filter(|g| g.start != g.end && inside(g)) {
        let mut kid = None;
        for a in path(g) {
            let known = held.contains_key(&a);
            let h = held.entry(a).or_default();
            if let Some(k) = kid {
                h.kids = Some((h.kids.map_or(k, |(first, _)| first), k));
            }
            if known || a == p.node {
                break;
            }
            kid = Some(a);
        }
    }
    if held.is_empty() {
        return Ok(Vec::new());
    }
    // Of the paragraph only the children from the first to the last that hold a
    // character of the span are looked at.
    if let Some(h) = held.get_mut(&p.node) {
        (h.before, h.after) = (true, true);
    }
    for g in p.segs.iter().filter(|g| g.start != g.end && !inside(g)) {
        for a in path(g).take_while(|&a| a != p.node) {
            if let Some(h) = held.get_mut(&a) {
                h.before |= g.start < s.start;
                h.after |= g.start >= s.start;
            }
        }
    }
    let mut ents = Vec::new();
    collect_units(p.node, &held, &mut ents)?;
    // The zero-width elements before the first unit and after the last stay
    // outside.
    let Some(first) = ents.iter().position(|&(_, zero)| !zero) else {
        return Ok(Vec::new());
    };
    let last = ents.iter().rposition(|&(_, zero)| !zero).unwrap_or(first);
    Ok(ents[first..=last].iter().map(|&(n, _)| n).collect())
}

/// RenumberCopy gives the pending format change in run's properties (a
/// copy a split made) a fresh revision id from ids, when ids is set.
pub fn renumber_copy(h: &Handle, ids: Ids, run: Node) -> std::result::Result<(), gostd::Error> {
    let Some(ids) = ids else {
        return Ok(());
    };
    let Some(ch) =
        docx_model::child_w(run, "rPr").and_then(|rpr| docx_model::child_w(rpr, "rPrChange"))
    else {
        return Ok(());
    };
    for a in ch.attrs() {
        if a.name == "id" || a.name.ends_with(":id") && !a.name.starts_with("xmlns:") {
            return h.set_node_attr(ch, a.name, &ids()?);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::select::tests::one;
    use docx_model::View;

    fn handle(x: &docx_model::XML) -> std::rc::Rc<Handle> {
        ooxml_edit::private(&docx_edit::format(), x.root().unwrap())
    }

    fn xml(n: Node) -> String {
        String::from_utf8(n.bytes()).unwrap()
    }

    // The run shapes: an end inside text, between leaves of one run, around
    // objects, inside wrappers, and markers at the edges.
    #[test]
    fn isolate_makes_whole_elements() {
        for (name, body, start, end, units, text) in [
            (
                "inside text",
                "<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>hello world</w:t></w:r></w:p>",
                2,
                7,
                "<w:r><w:rPr><w:b/></w:rPr><w:t>llo w</w:t></w:r>",
                "llo w",
            ),
            (
                "space at a split",
                "<w:p><w:r><w:t>hello world</w:t></w:r></w:p>",
                5,
                11,
                r#"<w:r><w:t xml:space="preserve"> world</w:t></w:r>"#,
                " world",
            ),
            (
                "same leaf",
                "<w:p><w:r><w:t>abcdef</w:t></w:r></w:p>",
                1,
                5,
                "<w:r><w:t>bcde</w:t></w:r>",
                "bcde",
            ),
            (
                "across a tab",
                "<w:p><w:r><w:t>one</w:t><w:tab/><w:t>two</w:t></w:r></w:p>",
                2,
                5,
                "<w:r><w:t>e</w:t><w:tab/><w:t>t</w:t></w:r>",
                "e\tt",
            ),
            (
                "leaf boundaries",
                r#"<w:p><w:r><w:t>a</w:t><w:br/><w:t>b</w:t><w:sym w:char="F0B7"/></w:r></w:p>"#,
                1,
                3,
                "<w:r><w:br/><w:t>b</w:t></w:r>",
                "\nb",
            ),
            (
                "equation",
                "<w:p><w:r><w:t>x=</w:t></w:r><m:oMath><m:r><m:t>y</m:t></m:r></m:oMath><w:r><w:t>!</w:t></w:r></w:p>",
                1,
                3,
                "<w:r><w:t>=</w:t></w:r>|<m:oMath><m:r><m:t>y</m:t></m:r></m:oMath>",
                "=\u{fffc}",
            ),
            (
                "markers inside and at the edges",
                r#"<w:p><w:r><w:t>ab</w:t></w:r><w:bookmarkStart w:id="1" w:name="x"/><w:r><w:t>cd</w:t></w:r><w:proofErr w:type="spellStart"/><w:r><w:t>ef</w:t></w:r><w:bookmarkEnd w:id="1"/><w:r><w:t>gh</w:t></w:r></w:p>"#,
                2,
                6,
                r#"<w:r><w:t>cd</w:t></w:r>|<w:proofErr w:type="spellStart"/>|<w:r><w:t>ef</w:t></w:r>"#,
                "cdef",
            ),
            (
                "field characters go outside",
                r#"<w:p><w:r><w:t>ab</w:t><w:fldChar w:fldCharType="begin"/><w:t>cd</w:t></w:r></w:p>"#,
                2,
                4,
                "<w:r><w:t>cd</w:t></w:r>",
                "cd",
            ),
            (
                "part of a revision",
                r#"<w:p><w:ins w:id="1"><w:r><w:t>abc</w:t></w:r><w:r><w:t>de</w:t></w:r></w:ins><w:r><w:t>f</w:t></w:r></w:p>"#,
                2,
                6,
                "<w:r><w:t>c</w:t></w:r>|<w:r><w:t>de</w:t></w:r>|<w:r><w:t>f</w:t></w:r>",
                "cdef",
            ),
            (
                "whole revision",
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:del w:id="1"><w:r><w:delText>bc</w:delText></w:r></w:del><w:r><w:t>d</w:t></w:r></w:p>"#,
                1,
                3,
                r#"<w:del w:id="1"><w:r><w:delText>bc</w:delText></w:r></w:del>"#,
                "bc",
            ),
            (
                "deleted text split",
                r#"<w:p><w:del w:id="1"><w:r><w:delText>bc</w:delText></w:r></w:del></w:p>"#,
                1,
                2,
                "<w:r><w:delText>c</w:delText></w:r>",
                "c",
            ),
            (
                "hyperlink",
                r#"<w:p><w:hyperlink r:id="r1"><w:r><w:t>link</w:t></w:r></w:hyperlink><w:r><w:t>s</w:t></w:r></w:p>"#,
                0,
                5,
                r#"<w:hyperlink r:id="r1"><w:r><w:t>link</w:t></w:r></w:hyperlink>|<w:r><w:t>s</w:t></w:r>"#,
                "links",
            ),
            (
                "astral characters",
                "<w:p><w:r><w:t>a😀b</w:t></w:r></w:p>",
                1,
                2,
                "<w:r><w:t>😀</w:t></w:r>",
                "😀",
            ),
        ] {
            let (x, p) = one(body);
            let views = [View::Current, View::Baseline, View::All];
            let before = views.map(|v| read(p).text(v));
            let s = Span {
                para: p,
                start,
                end,
            };
            let iso = isolate(&handle(&x), s, None).unwrap();
            assert_eq!(
                iso.units
                    .iter()
                    .map(|&u| xml(u))
                    .collect::<Vec<_>>()
                    .join("|"),
                units,
                "{name}"
            );
            let segs = read(p).segs;
            let held = segs
                .iter()
                .filter(|g| iso.units.iter().any(|&u| docx_model::within(g.leaf, u)));
            assert_eq!(held.map(|g| &*g.text).collect::<String>(), text, "{name}");
            assert_eq!(views.map(|v| read(p).text(v)), before, "{name}");
            // Isolating again changes nothing.
            let once = xml(p);
            isolate(&handle(&x), s, None).unwrap();
            assert_eq!(xml(p), once, "{name}");
        }
    }

    // Markup the taxonomy does not name, and runs whose properties follow
    // their content, are never split or rewritten: a span isolates with them
    // as they are, or is refused with the paragraph unchanged.
    #[test]
    fn isolate_refuses_or_preserves() {
        for (name, body, start, end, want, unknown) in [
            (
                "bare text",
                "<w:p><w:t>bare</w:t></w:p>",
                1,
                2,
                Some(err_range()),
                0,
            ),
            (
                "alternate content",
                r#"<w:p><mc:AlternateContent><mc:Choice Requires="x"><w:r><w:t>abc</w:t></w:r></mc:Choice><mc:Fallback><w:r><w:t>abc</w:t></w:r></mc:Fallback></mc:AlternateContent></w:p>"#,
                1,
                3,
                Some(err_alternate_content()),
                0,
            ),
            (
                "range",
                "<w:p><w:r><w:t>ab</w:t></w:r></w:p>",
                1,
                3,
                Some(err_range()),
                0,
            ),
            (
                "zero-width unknown inside",
                r#"<w:p><w:r><w:t>ab</w:t></w:r><x:mark xmlns:x="urn:example"/><w:r><w:t>cd</w:t></w:r></w:p>"#,
                1,
                3,
                None,
                1,
            ),
            (
                "unknown wrapper whole",
                r#"<w:p><w:r><w:t>a</w:t></w:r><x:wrap xmlns:x="urn:example"><w:r><w:t>bc</w:t></w:r></x:wrap><w:r><w:t>d</w:t></w:r></w:p>"#,
                1,
                3,
                None,
                1,
            ),
            (
                "end inside an unknown wrapper",
                r#"<w:p><x:wrap xmlns:x="urn:example"><w:r><w:t>bc</w:t></w:r></x:wrap></w:p>"#,
                0,
                1,
                Some(err_unknown()),
                0,
            ),
            (
                "unknown w element whole",
                "<w:p><w:r><w:t>a</w:t><w:futureLeaf/><w:t>b</w:t></w:r></w:p>",
                0,
                2,
                None,
                1,
            ),
            (
                "properties after content",
                "<w:p><w:r><w:t>ab</w:t><w:rPr><w:b/></w:rPr><w:t>c</w:t></w:r></w:p>",
                0,
                1,
                Some(err_run_order()),
                0,
            ),
            (
                "properties after content, split after them",
                "<w:p><w:r><w:t>ab</w:t><w:rPr><w:b/></w:rPr><w:t>c</w:t></w:r></w:p>",
                2,
                3,
                None,
                0,
            ),
        ] {
            let (x, p) = one(body);
            let before = xml(p);
            match (
                isolate(
                    &handle(&x),
                    Span {
                        para: p,
                        start,
                        end,
                    },
                    None,
                ),
                want,
            ) {
                (Ok(iso), None) => assert_eq!(iso.unknown().len(), unknown, "{name}"),
                (Err(err), Some(want)) => {
                    assert!(err.is(&want), "{name}: {err}");
                    assert_eq!(xml(p), before, "{name}: the refusal changed the paragraph");
                }
                (got, want) => panic!("{name}: got {got:?}, want {want:?}"),
            }
        }
    }

    // Bare text stands between characters, in no text: a span holds it only
    // with characters on both sides.
    #[test]
    fn stray_content_is_held_between_characters() {
        let (_x, p) =
            one("<w:p><w:r><w:t>a</w:t></w:r><w:t>bare</w:t><w:r><w:t>b</w:t></w:r></w:p>");
        let para = read(p);
        assert_eq!(para.text(View::All), "ab");
        for (start, end, want) in [(0, 2, true), (0, 1, false), (1, 2, false), (1, 1, false)] {
            assert_eq!(
                holds_stray(
                    &para,
                    Span {
                        para: p,
                        start,
                        end
                    }
                ),
                want,
                "[{start}, {end})"
            );
        }
    }
}
