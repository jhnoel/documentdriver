use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;

/// RevWrap is the tracked-change wrapper a segment sits in.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum RevWrap {
    #[default]
    WrapNone = 0,
    WrapIns = 1,
    WrapDel = 2,
}

/// Segment is one element of a paragraph's text (ShownAs: a text,
/// character or object element) with its character span in the
/// paragraph's all-view text, where deleted text still occupies
/// positions, or a stray element (ShownStray), which occupies none: it
/// stands between characters, and a selection must not span it. Offsets
/// count Unicode scalar values.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Segment {
    pub text: Cow<'static, str>,
    /// the w:t, w:delText, w:br, w:cr, object or stray element
    pub leaf: Node,
    /// the enclosing w:r, or nil (see BuildSegments)
    pub run: Option<Node>,
    /// the enclosing w:ins/w:del wrapper, or nil
    pub wrapper: Option<Node>,
    pub wrap: RevWrap,
    pub start: i64,
    pub end: i64,
    /// Stray: Leaf is content read does not show (ShownStray); Text is
    /// empty and Start equals End.
    pub stray: bool,
}

/// BuildSegments returns the paragraph's segments in document order, its
/// elements counted as ParagraphText counts them (ShownAs). Nested story
/// paragraphs and paragraph properties occupy no offsets; of a
/// paragraph-level mc:AlternateContent only the effective branch does.
///
/// docxdriver 0.5.2 panics ("text element inside a run") on a w:t or
/// w:delText that is not inside a w:r of the paragraph; here such a leaf
/// is a stray segment.
pub fn build_segments(p: Node) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut off = 0;
    collect_segments(p, None, RevWrap::WrapNone, false, &mut off, &mut out);
    out
}

/// segments_between reads part of paragraph p: the segments after leaf after
/// (from p's start without it) to the end of the first element, met walking on
/// and out from there, that holds leaf until (to p's end without it), with the
/// element. off is the all-view offset of the first one. It is None where the
/// part cannot be read alone: either leaf lies in an mc:AlternateContent, or
/// until does not follow after.
pub fn segments_between(
    p: Node,
    after: Option<Node>,
    until: Option<Node>,
    mut off: i64,
) -> Option<(Vec<Segment>, Option<Node>)> {
    let above = |n: Node| std::iter::successors(Some(n), |a| a.parent()).take_while(|&a| a != p);
    if [after, until]
        .into_iter()
        .flatten()
        .any(|leaf| above(leaf).skip(1).any(|a| is_local(a, "AlternateContent")))
    {
        return None;
    }
    let mut out = Vec::new();
    let (mut parent, mut next) = match after {
        Some(leaf) => (leaf.parent()?, leaf.next_sibling()),
        None => (p, p.first_child()),
    };
    loop {
        let wrapper = above(parent).find(|&a| is_rev_ins(a) || is_rev_del(a));
        let wrap = match wrapper {
            Some(w) if is_rev_ins(w) => RevWrap::WrapIns,
            Some(_) => RevWrap::WrapDel,
            None => RevWrap::WrapNone,
        };
        let in_run = is_w(parent, "r");
        while let Some(c) = next {
            collect_segment(c, wrapper, wrap, in_run, &mut off, &mut out);
            if until.is_some_and(|leaf| within(leaf, c)) {
                return Some((out, Some(c)));
            }
            next = c.next_sibling();
        }
        if parent == p {
            return until.is_none().then_some((out, None));
        }
        next = parent.next_sibling();
        parent = parent.parent()?;
    }
}

/// collectSegments appends the segments of n's children to out, advancing
/// off by rune counts; inRun says whether n is a run.
pub(crate) fn collect_segments(
    n: Node,
    wrapper: Option<Node>,
    wrap: RevWrap,
    in_run: bool,
    off: &mut i64,
    out: &mut Vec<Segment>,
) {
    for c in n.children_seq() {
        collect_segment(c, wrapper, wrap, in_run, off, out);
    }
}

/// collect_segment appends the segments of c to out, a child of a run
/// (in_run) or of other paragraph content.
fn collect_segment(
    c: Node,
    wrapper: Option<Node>,
    wrap: RevWrap,
    in_run: bool,
    off: &mut i64,
    out: &mut Vec<Segment>,
) {
    let s = shown_as(c, in_run);
    match s {
        Shown::ShownRun => collect_segments(c, wrapper, wrap, true, off, out),
        Shown::ShownContent => {
            if is_rev_ins(c) {
                collect_segments(c, Some(c), RevWrap::WrapIns, false, off, out);
            } else if is_rev_del(c) {
                collect_segments(c, Some(c), RevWrap::WrapDel, false, off, out);
            } else {
                collect_segments(c, wrapper, wrap, false, off, out);
            }
        }
        Shown::ShownBranch => {
            if let Some(b) = alternate_content_branch(c) {
                collect_segments(b, wrapper, wrap, false, off, out);
            }
        }
        Shown::ShownStray => out.push(Segment {
            text: Cow::Borrowed(""),
            leaf: c,
            run: enclosing_run(c),
            wrapper,
            wrap,
            start: *off,
            end: *off,
            stray: true,
        }),
        Shown::ShownText | Shown::ShownDeleted | Shown::ShownChar | Shown::ShownObject => {
            let text = s.text(c);
            let n = text.chars().count() as i64;
            out.push(Segment {
                text,
                leaf: c,
                run: enclosing_run(c),
                wrapper,
                wrap,
                start: *off,
                end: *off + n,
                stray: false,
            });
            *off += n;
        }
        Shown::ShownNot => {}
    }
}

/// enclosingRun returns the nearest w:r ancestor of n below its paragraph.
pub(crate) fn enclosing_run(n: Node) -> Option<Node> {
    let mut cur = n.parent();
    while let Some(p) = cur {
        if is_w(p, "r") {
            return Some(p);
        }
        if is_w(p, "p") {
            return None;
        }
        cur = p.parent();
    }
    None
}

/// AllText concatenates the segments' text.
pub fn all_text(segs: &[Segment]) -> String {
    segs.iter().map(|s| &*s.text).collect()
}

/// CharSlice returns the characters [start, end) of s, counting Unicode
/// scalar values; out-of-range bounds are clipped.
pub fn char_slice(s: &str, start: i64, end: i64) -> String {
    if end <= start {
        return String::new();
    }
    let (mut b0, mut b1) = (s.len(), s.len());
    for (i, (pos, _)) in s.char_indices().enumerate() {
        if i as i64 == start {
            b0 = pos;
        }
        if i as i64 == end {
            b1 = pos;
            break;
        }
    }
    if b0 > b1 {
        return String::new();
    }
    s[b0..b1].to_string()
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn char_slices() {
        for (s, start, end, want) in [
            ("😀ab", 0, 1, "😀"),
            ("😀ab", 1, 3, "ab"),
            ("abc", 2, 9, "c"),
            ("abc", 5, 9, ""),
            ("abc", 2, 1, ""),
            ("abc", -1, 2, ""),
        ] {
            assert_eq!(char_slice(s, start, end), want, "{s:?} {start} {end}");
        }
    }

    /// An mc:AlternateContent in a run is one object segment; a text leaf
    /// outside a run is a stray segment without a run.
    #[test]
    fn segments() {
        let body = concat!(
            r#"<w:p><w:r><w:t>abc</w:t></w:r><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:r><w:t>wrong</w:t></w:r></mc:Choice>"#,
            r#"<mc:Fallback><w:t>def</w:t></mc:Fallback></mc:AlternateContent></w:r><w:r><w:t>ghi</w:t></w:r></w:p>"#,
            r#"<w:p><w:t>bare</w:t><w:r><w:t>run</w:t></w:r></w:p>"#
        );
        let x = parse_xml(format!(r#"<w:document xmlns:w="{NSW}" xmlns:mc="{NSMC}"><w:body>{body}</w:body></w:document>"#).as_bytes()).unwrap();
        let ps = x.paragraphs();
        let segs = build_segments(ps[0].node);
        let got: Vec<_> = segs.iter().map(|s| (&*s.text, s.start, s.end)).collect();
        assert_eq!(got, [("abc", 0, 3), ("\u{fffc}", 3, 4), ("ghi", 4, 7)]);
        assert_eq!(segs[1].run.and_then(|r| r.parent()), Some(ps[0].node));
        let segs = build_segments(ps[1].node);
        assert_eq!(segs.len(), 2);
        assert!(segs[0].run.is_none() && segs[0].stray && segs[1].run.is_some());
    }
}
