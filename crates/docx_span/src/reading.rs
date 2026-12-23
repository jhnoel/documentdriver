use crate::select::shown_in;
use crate::*;
use docx_model::{Segment, View};
use ooxml_tree::Node;

/// Piece is one segment of a Reading: the segment, the views that show it
/// and the characters each view shows before it.
struct Piece {
    seg: Segment,
    shown: [bool; 3],
    at: [i64; 3],
}

impl Piece {
    /// len returns the number of characters of the segment.
    fn len(&self) -> i64 {
        self.seg.end - self.seg.start
    }

    /// end returns the characters each view shows up to the segment's end.
    fn end(&self) -> [i64; 3] {
        let mut out = self.at;
        for (n, shown) in out.iter_mut().zip(self.shown) {
            *n += if shown { self.len() } else { 0 };
        }
        out
    }

    /// move_to puts the segment where at characters of each view precede it.
    fn move_to(&mut self, at: [i64; 3]) {
        let n = self.len();
        self.at = at;
        self.seg.start = at[View::All as usize];
        self.seg.end = self.seg.start + n;
    }
}

/// Reading is the reading of a paragraph an operation makes several edits
/// in, kept as the paragraph stands: window gives the part an edit looks at
/// and changes, and put or renew takes it back, so each edit costs what lies
/// between it and the edit before it, not the whole paragraph.
pub struct Reading {
    node: Node,
    /// The segments before a place in the paragraph, in order.
    before: Vec<Piece>,
    /// The segments after that place, the nearest one last. Their offsets
    /// are those they had when they were put there: next gives the present
    /// ones.
    after: Vec<Piece>,
    /// Para's split, kept from one part to the next.
    split: Option<(Node, Vec<Node>)>,
}

impl Reading {
    /// New returns para, the reading of a whole paragraph as it stands.
    pub fn new(para: Para) -> Reading {
        let mut r = Reading {
            node: para.node,
            before: Vec::with_capacity(para.segs.len()),
            after: Vec::new(),
            split: None,
        };
        r.put(para);
        r
    }

    /// place returns the characters of each view before the place.
    fn place(&self) -> [i64; 3] {
        self.before.last().map_or([0; 3], Piece::end)
    }

    /// next moves the place over the next segment.
    fn next(&mut self) -> Option<&Piece> {
        let at = self.place();
        let mut p = self.after.pop()?;
        p.move_to(at);
        self.before.push(p);
        self.before.last()
    }

    /// back moves the place over the segment before it.
    fn back(&mut self) {
        self.after.extend(self.before.pop());
    }

    /// Window takes out the part of the paragraph that isolating characters
    /// [start, end) of view v's text (a point when they are equal), and
    /// replacing or inserting there, looks at: the segments of the
    /// characters, those between them and the nearest character of any view
    /// on each side, and every other segment of the runs at its ends.
    /// Whatever holds a character of the range and one outside it also holds
    /// one of those two. For a point the part reaches to the text a new run
    /// there takes its formatting from: the nearest before it that is not a
    /// line break, else after it.
    pub fn window(&mut self, v: View, start: i64, end: i64) -> Para {
        let vi = v as usize;
        while self.before.last().is_some_and(|p| p.end()[vi] >= start) {
            self.back();
        }
        let mut first = self.before.len();
        // To the segment that holds the last character before the range, or
        // to the start of the paragraph.
        while start > 0 && self.place()[vi] < start && self.next().is_some() {
            first = self.before.len() - 1;
        }
        // To the end of the range: its last character, or for a point at the
        // start of the text the character after it.
        let to = end.max(1);
        while self.place()[vi] < to && self.next().is_some() {}
        // To the next character of any view.
        while self.next().is_some_and(|p| p.len() == 0) {}
        if start == end {
            let text = |p: &Piece| p.shown[vi] && p.seg.text.contains(|c| c != '\n');
            let near = |p: &Piece| {
                let n = (start - p.at[vi]).max(0) as usize;
                p.shown[vi] && p.seg.text.chars().take(n).any(|c| c != '\n')
            };
            if !self.before[first..].iter().any(near) {
                first = self.before[..first].iter().rposition(text).unwrap_or(0);
                if !self.before[first..].iter().any(text) {
                    while self.next().is_some_and(|p| !text(p)) {}
                }
            }
        }
        let p = self.node;
        let ruby = |leaf: Node| {
            std::iter::successors(leaf.parent(), |a| a.parent())
                .take_while(|&a| a != p)
                .any(|a| docx_model::is_w(a, "ruby"))
        };
        if let Some(leaf) = self.before.get(first).map(|p| p.seg.leaf)
            && ruby(leaf)
            && let Some(run) = top_run(leaf, p)
        {
            while first > 0 && docx_model::within(self.before[first - 1].seg.leaf, run) {
                first -= 1;
            }
        }
        if let Some(run) = self.before.last().and_then(|l| top_run(l.seg.leaf, p)) {
            while self
                .after
                .last()
                .is_some_and(|p| docx_model::within(p.seg.leaf, run))
            {
                self.next();
            }
        }
        let base = self.before.get(first).map_or([0; 3], |p| p.at);
        let (segs, shown) = self.before.drain(first..).map(|p| (p.seg, p.shown)).unzip();
        let para = Para {
            node: p,
            segs,
            shown,
            base,
            split: self.split.take(),
        };
        para.check();
        para
    }

    /// Put takes back the part window gave, as isolating a span left it.
    pub fn put(&mut self, para: Para) {
        self.split = para.split;
        for (seg, shown) in para.segs.into_iter().zip(para.shown) {
            let at = self.place();
            self.before.push(Piece { seg, shown, at });
        }
    }

    /// Renew takes back the part window gave after an edit that changed the
    /// paragraph between the characters before and after s, a span isolated
    /// in para: it reads the changed part again.
    pub fn renew(&mut self, para: Para, s: Span) {
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for (seg, shown) in para.segs.into_iter().zip(para.shown) {
            if seg.end <= s.start {
                left.push((seg, shown));
            } else if seg.start >= s.end {
                right.push((seg, shown));
            }
        }
        let empty = |(seg, _): &(Segment, [bool; 3])| seg.start == seg.end;
        left.truncate(left.iter().rposition(|p| !empty(p)).map_or(0, |i| i + 1));
        right.drain(..right.iter().position(|p| !empty(p)).unwrap_or(right.len()));
        for (seg, shown) in left {
            let at = self.place();
            self.before.push(Piece { seg, shown, at });
        }
        let until = right.first().map(|(seg, _)| seg.leaf);
        for (seg, shown) in right.into_iter().rev() {
            let at = [0; 3]; // next gives it
            self.after.push(Piece { seg, shown, at });
        }
        let after = self.before.last().map(|p| p.seg.leaf);
        let off = self.place()[View::All as usize];
        // Without a character on one side the part ends with the paragraph.
        let part = docx_model::segments_between(self.node, after, until, off)
            .filter(|_| until.is_some() || self.after.is_empty());
        let Some((segs, last)) = part else {
            *self = Reading::new(read(self.node));
            return;
        };
        while let (Some(last), Some(p)) = (last, self.after.last())
            && docx_model::within(p.seg.leaf, last)
        {
            self.after.pop();
        }
        for seg in segs {
            let (at, shown) = (self.place(), shown_in(self.node, &seg));
            self.before.push(Piece { seg, shown, at });
        }
        self.check();
    }

    /// check asserts, in a debug build, that the reading is what reading the
    /// paragraph gives.
    fn check(&self) {
        if !cfg!(debug_assertions) || !few(self.node, &mut { CHECKED }) {
            return;
        }
        let whole = read(self.node);
        let mut at = [0; 3];
        let mut kept = Vec::new();
        for p in self.before.iter().chain(self.after.iter().rev()) {
            let mut p = Piece {
                seg: p.seg.clone(),
                ..*p
            };
            p.move_to(at);
            at = p.end();
            kept.push(p);
        }
        for p in &self.before {
            assert_eq!(p.at[View::All as usize], p.seg.start, "the place kept");
        }
        let (segs, shown): (Vec<_>, Vec<_>) = kept.into_iter().map(|p| (p.seg, p.shown)).unzip();
        assert_eq!((segs, shown), (whole.segs, whole.shown), "the reading kept");
    }
}

/// top_run returns the outermost run of paragraph p that holds leaf.
fn top_run(leaf: Node, p: Node) -> Option<Node> {
    std::iter::successors(leaf.parent(), |a| a.parent())
        .take_while(|&a| a != p)
        .filter(|&a| docx_model::is_w(a, "r"))
        .last()
}

impl Para {
    /// check asserts, in a debug build, that para is what reading the
    /// paragraph, or that part of it, gives. It leaves out paragraphs of many
    /// nodes, which would take the square of their number.
    pub(crate) fn check(&self) {
        if !cfg!(debug_assertions) || self.segs.is_empty() || !few(self.node, &mut { CHECKED }) {
            return;
        }
        let whole = read(self.node);
        let from = whole
            .segs
            .iter()
            .position(|s| s.leaf == self.segs[0].leaf)
            .unwrap_or(whole.segs.len());
        let to = (from + self.segs.len()).min(whole.segs.len());
        assert_eq!(self.segs, whole.segs[from..to], "the segments kept");
        assert_eq!(self.shown, whole.shown[from..to], "the views kept");
        for (v, base) in self.base.into_iter().enumerate() {
            let before = whole.segs[..from].iter().zip(&whole.shown);
            let n: i64 = before
                .filter(|(_, shown)| shown[v])
                .map(|(s, _)| s.end - s.start)
                .sum();
            assert_eq!(base, n, "the characters before");
        }
    }
}

/// CHECKED is the number of nodes up to which a debug build checks the
/// reading kept of a paragraph.
const CHECKED: usize = 1000;

/// few reports whether at most left nodes lie below n, and takes their number
/// from left.
fn few(n: Node, left: &mut usize) -> bool {
    n.children_seq().all(|c| {
        *left = left.saturating_sub(1);
        *left > 0 && few(c, left)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::select::tests::one;

    /// Isolating a range of the final view in the window of a reading does
    /// what isolating it in the whole reading does, and the reading is still
    /// the paragraph's after the range is removed (Para::check and
    /// Reading::check).
    #[test]
    fn a_window_isolates_as_the_paragraph() {
        let current = View::Current;
        for body in [
            "<w:p/>",
            "<w:p><w:r><w:t>abcd</w:t><w:br/><w:t>e</w:t><w:tab/></w:r></w:p>",
            r#"<w:p><w:r><w:br/><w:t/><w:br/></w:r><w:r><w:t>ab</w:t></w:r><w:bookmarkEnd w:id="1"/><w:t>x</w:t><w:r><w:t>c</w:t></w:r></w:p>"#,
            r#"<w:p><w:del w:id="1"><w:r><w:delText>no</w:delText></w:r></w:del><w:ins w:id="2"><w:hyperlink><w:r><w:t>abc</w:t></w:r><w:proofErr/><w:r><w:t>de</w:t></w:r></w:hyperlink><w:proofErr/></w:ins><w:del w:id="3"><w:r><w:delText>no</w:delText></w:r></w:del><w:r><w:t>f</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:ruby><w:rt><w:r><w:t>ab</w:t></w:r></w:rt><w:rubyBase><w:r><w:t>c</w:t></w:r></w:rubyBase></w:ruby><w:t>d</w:t></w:r><w:r><w:t>e</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:t>a</w:t></w:r><mc:AlternateContent><mc:Choice Requires="x"/><mc:Fallback><w:r><w:t>bc</w:t></w:r></mc:Fallback></mc:AlternateContent><x:y xmlns:x="urn:x"><w:r><w:t>de</w:t></w:r></x:y><w:r><w:t>f</w:t></w:r></w:p>"#,
        ] {
            let n = read(one(body).1).text(current).chars().count() as i64;
            for (a, b) in (0..=n).flat_map(|a| (a..=n).map(move |b| (a, b))) {
                let xml = |ns: &[Node]| -> Vec<Vec<u8>> { ns.iter().map(|n| n.bytes()).collect() };
                let span = |p: &Para| {
                    if a < b {
                        return p.select(current, a, b).unwrap();
                    }
                    let at = p.point(current, a).unwrap();
                    Span {
                        para: p.node,
                        start: at,
                        end: at,
                    }
                };
                let done = |r: &Result<(Isolated, Para), gostd::Error>, p: Node| {
                    let got = match r {
                        Ok((iso, _)) => (iso.span.start, iso.span.end, xml(&iso.units)),
                        Err(err) => (0, 0, vec![err.to_string().into_bytes()]),
                    };
                    (got, p.bytes())
                };
                let handle = |x: &docx_model::XML| {
                    ooxml_edit::private(&docx_edit::format(), x.root().unwrap())
                };
                let (x, p) = one(body);
                let whole = read(p);
                let s = span(&whole);
                let want = done(&isolate_from(&handle(&x), whole, s, None), p);

                let (x, p) = one(body);
                let h = handle(&x);
                let mut reading = Reading::new(read(p));
                let part = reading.window(current, a, b);
                let s = span(&part);
                let got = isolate_from(&h, part, s, None);
                assert_eq!(done(&got, p), want, "{body} [{a}, {b})");
                if let Ok((iso, part)) = got {
                    for u in iso.units {
                        h.remove_node(u).unwrap();
                    }
                    reading.renew(part, s);
                    let whole = reading.window(View::All, 0, 1 << 20);
                    assert_eq!(whole.text(View::All), read(p).text(View::All));
                }
            }
        }
    }
}
