use docx_model::{Shown, View};
use gostd::errorf;
use gostd::unicode::utf8::rune_count_in_string;
use ooxml_tree::Node;

gostd::sentinel! {
    /// ErrRange is returned for a character range outside a paragraph's text.
    pub fn err_range = "span: range outside the paragraph's text"
}

/// Para is one paragraph of a working tree, read for selection: its
/// segments (model.BuildSegments) and, per segment, whether each
/// tracked-change view shows it. It is a snapshot: after a mutation, read
/// the paragraph again.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Para {
    pub node: Node,
    /// Segs are the paragraph's text leaves in document order, with their
    /// all-view offsets.
    pub segs: Vec<docx_model::Segment>,
    /// per segment, per view
    pub(crate) shown: Vec<[bool; 3]>,
}

/// Read reads paragraph p (a w:p of a working tree or of the read model).
pub fn read(p: Node) -> Para {
    let segs = docx_model::build_segments(p);
    let shown = segs.iter().map(|s| shown_in(p, s)).collect();
    Para {
        node: p,
        segs,
        shown,
    }
}

/// shown_in reports, per view, whether segment s of paragraph p is in the
/// view's text.
fn shown_in(p: Node, s: &docx_model::Segment) -> [bool; 3] {
    let mut out = [false; 3];
    if s.stray {
        return out; // in no view's text
    }
    let (mut in_ins, mut in_del) = (false, false);
    let mut at = s.leaf.parent();
    while let Some(a) = at.filter(|&a| a != p) {
        in_ins = in_ins || docx_model::is_rev_ins(a);
        in_del = in_del || docx_model::is_rev_del(a);
        at = a.parent();
    }
    // The rule of model.ParagraphText.
    let sh = if docx_model::is_w(s.leaf, "delText") {
        Shown::ShownDeleted
    } else {
        Shown::ShownText
    };
    for v in [View::Current, View::Baseline, View::All] {
        out[v as usize] = sh.in_view(v, in_ins, in_del);
    }
    out
}

impl Para {
    /// Len returns the length of the paragraph's all-view text in characters.
    pub fn len(&self) -> i64 {
        self.segs.last().map_or(0, |s| s.end)
    }

    /// Shows reports whether view v shows segment i.
    pub fn shows(&self, v: docx_model::View, i: i64) -> bool {
        self.shown[i as usize][v as usize]
    }

    /// Text returns the paragraph's text in view v: model.ParagraphText's.
    pub fn text(&self, v: docx_model::View) -> String {
        self.shown_segs(v).map(|s| &*s.text).collect()
    }

    /// shown_segs yields the segments view v shows, in order.
    fn shown_segs(&self, v: View) -> impl Iterator<Item = &docx_model::Segment> {
        self.segs
            .iter()
            .zip(&self.shown)
            .filter(move |(_, shown)| shown[v as usize])
            .map(|(s, _)| s)
    }

    /// toAll maps each character of view v's text to its all-view offset.
    pub(crate) fn to_all(&self, v: docx_model::View) -> Vec<i64> {
        self.shown_segs(v)
            .flat_map(|s| (0..rune_count_in_string(&s.text)).map(|k| s.start + k))
            .collect()
    }
}

/// Span is a character range [Start, End) of a paragraph in its all-view
/// offsets, where deleted text still occupies positions (the offsets of
/// read's revision and comment locators).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub para: Node,
    pub start: i64,
    pub end: i64,
}

impl Span {
    /// Empty reports whether the span covers no character (an insertion
    /// point).
    pub fn empty(self) -> bool {
        self.start >= self.end
    }
}

impl Para {
    /// Select maps characters [start, end) of view v's text to a span. A
    /// non-empty range runs from the all-view position of its first character
    /// to just after its last, so content view v hides between them is inside;
    /// an empty range is the point before character start of the view (after
    /// its last character at the end).
    pub fn select(
        &self,
        v: docx_model::View,
        start: i64,
        end: i64,
    ) -> std::result::Result<Span, gostd::Error> {
        let to = self.to_all(v);
        let n = to.len() as i64;
        if start < 0 || end < start || end > n {
            let e = err_range();
            return Err(errorf!(wrap e; "{e}: [{start}, {end}) of {n} characters"));
        }
        let (start, end) = if start < end {
            (to[start as usize], to[end as usize - 1] + 1)
        } else if start < n {
            (to[start as usize], to[start as usize])
        } else {
            let last = to.last().map_or(0, |&i| i + 1);
            (last, last)
        };
        Ok(Span {
            para: self.node,
            start,
            end,
        })
    }

    /// SelectAll returns the span of view v's whole text (a whole-paragraph
    /// anchor).
    pub fn select_all(&self, v: docx_model::View) -> Span {
        let to = self.to_all(v);
        Span {
            para: self.node,
            start: to.first().map_or(0, |&i| i),
            end: to.last().map_or(0, |&i| i + 1),
        }
    }
}

/// Match is one occurrence of a needle in a view's text: its character
/// range in that view and its span.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Match {
    /// in the view's text
    pub start: i64,
    pub end: i64,
    pub span: Span,
}

impl Para {
    /// Find returns the non-overlapping occurrences of needle in view v's
    /// text, left to right (as find and docxdriver's select count them). An
    /// empty needle matches nothing.
    pub fn find(&self, v: docx_model::View, needle: &str) -> Vec<Match> {
        if needle.is_empty() {
            return Vec::new();
        }
        let text = self.text(v);
        let n = rune_count_in_string(needle);
        let to = self.to_all(v);
        let mut out = Vec::new();
        let (mut from, mut start) = (0, 0);
        for (at, _) in text.match_indices(needle) {
            start += rune_count_in_string(&text[from..at]);
            let end = start + n;
            let span = Span {
                para: self.node,
                start: to[start as usize],
                end: to[end as usize - 1] + 1,
            };
            out.push(Match { start, end, span });
            (from, start) = (at + needle.len(), end);
        }
        out
    }

    /// Offsets maps each character of view v's text to its all-view offset.
    pub fn offsets(&self, v: docx_model::View) -> Vec<i64> {
        self.to_all(v)
    }

    /// Point returns the all-view insertion point just after the first n
    /// characters of view v's text: right after the n-th character (before
    /// any content the view hides after it), or before the first character
    /// when n is 0 (after any hidden content before it). With no character
    /// in the view it is the end of the paragraph.
    pub fn point(&self, v: docx_model::View, n: i64) -> std::result::Result<i64, gostd::Error> {
        let to = self.to_all(v);
        let len = to.len() as i64;
        if n < 0 || n > len {
            let e = err_range();
            return Err(errorf!(wrap e; "{e}: point {n} of {len} characters"));
        }
        Ok(if n > 0 {
            to[n as usize - 1] + 1
        } else {
            to.first().map_or(self.len(), |&i| i)
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// one parses a body holding the paragraph p.
    pub(crate) fn one(p: &str) -> (std::rc::Rc<docx_model::XML>, Node) {
        let head = format!(
            r#"<w:document xmlns:w="{}" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:mc="{}" xmlns:w14="{}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>"#,
            docx_model::NSW,
            docx_model::NSMC,
            docx_model::NSW14
        );
        let x = docx_model::parse_xml((head + p + "</w:body></w:document>").as_bytes()).unwrap();
        let p = docx_model::paragraphs_in(x.body().unwrap())[0].node;
        (x, p)
    }

    // Offsets in each view map to all-view spans that hold the hidden
    // content between the first and last selected characters.
    #[test]
    fn select_in_each_view() {
        let (_x, p) = one(
            r#"<w:p><w:r><w:t>ab</w:t></w:r><w:del w:id="1"><w:r><w:delText>XY</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t>cd</w:t></w:r></w:ins><w:r><w:tab/><w:t>e</w:t></w:r></w:p>"#,
        );
        let r = read(p);
        for (v, want) in [
            (View::Current, "abcd\te"),
            (View::Baseline, "abXY\te"),
            (View::All, "abXYcd\te"),
        ] {
            assert_eq!(r.text(v), want);
        }
        for (v, start, end, ws, we) in [
            (View::Current, 1, 3, 1, 5),  // "bc": the deleted XY lies between
            (View::Current, 2, 2, 4, 4),  // point before c
            (View::Current, 6, 6, 8, 8),  // point at the end
            (View::Baseline, 1, 5, 1, 7), // "bXY\t": the inserted cd between
            (View::All, 4, 7, 4, 7),
        ] {
            assert_eq!(
                r.select(v, start, end).unwrap(),
                Span {
                    para: p,
                    start: ws,
                    end: we
                }
            );
        }
        assert!(r.select(View::Current, 0, 7).unwrap_err().is(&err_range()));
        let span = Span {
            para: p,
            start: 5,
            end: 8,
        };
        assert_eq!(
            r.find(View::Current, "d\te"),
            [Match {
                start: 3,
                end: 6,
                span
            }]
        );
    }

    #[test]
    fn find_does_not_overlap() {
        let (_x, p) = one("<w:p><w:r><w:t>aaaa é aa</w:t></w:r></w:p>");
        let got: Vec<_> = read(p)
            .find(View::Current, "aa")
            .iter()
            .map(|m| (m.start, m.end))
            .collect();
        assert_eq!(got, [(0, 2), (2, 4), (7, 9)]);
    }
}
