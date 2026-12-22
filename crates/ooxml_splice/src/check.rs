use crate::*;
use gostd::Result;
use gostd::strings::bytes;
use ooxml_tree::ScanNode;
use std::borrow::Cow;
use std::collections::HashSet;

gostd::sentinel! {
    /// ErrSpan is returned by Check when a span is not a run of whole sibling
    /// nodes inside the document element.
    pub fn err_span = "splice: span is not a run of whole sibling nodes"
}

gostd::sentinel! {
    /// ErrReplacement is returned by Check when a replacement is not
    /// well-formed content where it lands.
    pub fn err_replacement = "splice: replacement is not well-formed content"
}

impl Patch {
    /// Check proves that the patched result is a well-formed XML document
    /// without building it: it scans the original once (which must be well
    /// formed) and checks that every span starts and ends at node boundaries
    /// of the same element, at or below the document element, so that it
    /// covers whole sibling nodes (an insertion point is such a boundary), and
    /// that every replacement is well-formed content in the namespace scope of
    /// that element. Then the result is the original with runs of whole
    /// sibling nodes swapped for well-formed content, which is well formed.
    /// Memory is in the original's depth and the number of replacements, not
    /// its size. A passing result is remembered until the patch changes.
    /// Over an original from NewWellFormed the scan stops once the last span
    /// is placed: what follows was already proved well formed.
    pub fn check(&self) -> Result<()> {
        let edits = self.edits.borrow();
        if self.checked.get() || edits.is_empty() {
            return Ok(());
        }
        let parent = vec![0; edits.len()];
        let mut c = Checker {
            src: &self.orig,
            p: self,
            edits: &edits,
            frames: Vec::new(),
            next_id: 0,
            i: 0,
            j: 0,
            parent,
            err: None,
        };
        if let Err(err) = ooxml_tree::scan_borrowed(&self.orig, &mut c)
            && !err.is(&err_placed())
        {
            return Err(c
                .err
                .unwrap_or_else(|| gostd::errorf!(wrap err; "splice: original: {err}")));
        }
        if let Some(e) = edits.get(c.i) {
            return Err(span_err(e.span, "starts"));
        }
        if let Some(e) = edits.get(c.j) {
            return Err(span_err(e.span, "ends"));
        }
        self.check_junctions()?;
        self.checked.set(true);
        Ok(())
    }

    /// checkJunctions checks the one fault that whole pieces cannot have
    /// alone but their concatenation can: "]]>" in character data across a
    /// junction, where text of one piece meets text of the next ("]]" before
    /// a deleted node and ">" after it). Pieces end at node boundaries, so a
    /// "]]>" across a junction is never markup (a CDATA section, comment or
    /// tag is whole within its piece), and nothing else in character data
    /// spans pieces: each piece is valid UTF-8 with whole references.
    pub(crate) fn check_junctions(&self) -> Result<()> {
        let orig = self.orig.as_bytes();
        let edits = self.edits.borrow();
        // The last bytes before the junction at hand, at most two of them.
        let mut left: Vec<u8> = Vec::with_capacity(4);
        let mut at = 0;
        let mut pieces = Vec::with_capacity(2 * edits.len() + 1);
        for e in edits.iter() {
            pieces.push(&orig[at..e.span.start as usize]);
            pieces.push(e.repl.as_bytes());
            at = e.span.end as usize;
        }
        pieces.push(&orig[at..]);
        pieces.retain(|p| !p.is_empty());
        for (q, piece) in pieces.iter().enumerate() {
            let right: Vec<u8> = pieces[q..]
                .iter()
                .flat_map(|p| p.iter())
                .take(2)
                .copied()
                .collect();
            if q > 0 && bytes::contains(&[&left[..], &right].concat(), b"]]>") {
                return Err(gostd::errorf!(wrap err_replacement();
                    "{}: \"]]>\" in character data where a replacement meets the original", err_replacement()));
            }
            left.extend_from_slice(&piece[piece.len().saturating_sub(2)..]);
            left.drain(..left.len().saturating_sub(2));
        }
        Ok(())
    }
}

gostd::sentinel! {
    /// errPlaced ends Check's scan of a proved original once every span is
    /// placed.
    pub(crate) fn err_placed = "splice: every span placed"
}

/// checker is the Visitor Check scans with. Each element inside the
/// document gets an id; a boundary is a position between two nodes of
/// one element's content (its start, its end, or between children), and
/// a span is valid when both its ends are boundaries of the same element.
pub(crate) struct Checker<'a> {
    pub(crate) src: &'a str,
    pub(crate) p: &'a Patch,
    pub(crate) edits: &'a [Edit],
    pub(crate) frames: Vec<Frame<'a>>,
    pub(crate) next_id: i64,
    /// i is the next edit whose start has not been reached, j the next
    /// whose end has not; parent holds, for each edit whose start was
    /// reached, the element it starts in.
    pub(crate) i: usize,
    pub(crate) j: usize,
    pub(crate) parent: Vec<i64>,
    pub(crate) err: Option<gostd::Error>,
}

/// frame is an open element: its id and the namespace declarations on
/// its start tag (attribute and value).
pub(crate) struct Frame<'a> {
    pub(crate) id: i64,
    pub(crate) decls: Vec<(&'a str, Cow<'a, str>)>,
}

impl<'a> ooxml_tree::ScanVisitor<'a> for Checker<'a> {
    /// Start records the element start tag as a boundary and opens its frame for span checking.
    fn start(&mut self, n: ScanNode<'a>) -> Result<()> {
        let (s, end) = n.span(); // the start tag's
        if !self.frames.is_empty() {
            self.boundary(s)?;
        }
        let tag = &self.src.as_bytes()[s as usize..end as usize];
        if tag.ends_with(b"/>") {
            return Ok(()); // self-closing: no content, End follows
        }
        let mut f = Frame {
            id: self.next_id,
            decls: Vec::new(),
        };
        self.next_id += 1;
        if bytes::contains(tag, b"xmlns") {
            f.decls = n
                .attrs_seq()
                .filter(|(name, _)| *name == "xmlns" || name.starts_with("xmlns:"))
                .collect();
        }
        self.frames.push(f);
        self.boundary(end)
    }

    /// End records the element end tag as a boundary and closes its frame.
    fn end(&mut self, n: ScanNode<'a>) -> Result<()> {
        let (s, e) = n.span();
        let text = &self.src.as_bytes()[s as usize..e as usize];
        if !text.ends_with(b"/>") {
            // Not self-closing: the content ends where the end tag starts.
            let close = text.iter().rposition(|&c| c == b'<').unwrap_or_default();
            self.boundary(s + close as i64)?;
            self.frames.pop();
        }
        if self.frames.is_empty() {
            return Ok(());
        }
        self.boundary(e)
    }

    /// Leaf records a leaf node's start and end as boundaries of the innermost element.
    fn leaf(&mut self, n: ScanNode<'a>) -> Result<()> {
        if self.frames.is_empty() {
            return Ok(()); // prolog, or after the document element
        }
        let (s, e) = n.span();
        self.boundary(s)?;
        self.boundary(e)
    }
}

impl Checker<'_> {
    /// boundary records that x is a boundary of the innermost open element:
    /// edits starting at x start there (and their replacement is checked in
    /// its scope), edits ending at x must have started in the same element.
    /// Boundaries arrive in increasing order, so an edit end or start passed
    /// over is not at a boundary.
    pub(crate) fn boundary(&mut self, x: i64) -> Result<()> {
        let id = self.frames.last().map_or(-1, |f| f.id);
        while let Some(e) = self.edits.get(self.i).filter(|e| e.span.start <= x) {
            if e.span.start < x {
                return self.fail(span_err(e.span, "starts"));
            }
            self.parent[self.i] = id;
            if let Err(err) = self.check_repl(&e.repl) {
                let msg = format!(
                    "{}: replacement of [{}, {}): {err}",
                    err_replacement(),
                    e.span.start,
                    e.span.end
                );
                return self.fail(gostd::errors::wrapping(msg, vec![err_replacement(), err]));
            }
            self.i += 1;
        }
        while let Some(Edit { span, .. }) =
            self.edits[..self.i].get(self.j).filter(|e| e.span.end <= x)
        {
            if span.end < x {
                return self.fail(span_err(*span, "ends"));
            }
            if self.parent[self.j] != id {
                return self.fail(gostd::errorf!(wrap err_span();
                    "{}: [{}, {}) starts and ends in different elements", err_span(), span.start, span.end));
            }
            self.j += 1;
        }
        if self.p.well_formed && self.j == self.edits.len() {
            return Err(err_placed());
        }
        Ok(())
    }

    /// fail records err for Check to return and returns it to stop the scan.
    pub(crate) fn fail(&mut self, err: gostd::Error) -> Result<()> {
        self.err = Some(err.clone());
        Err(err)
    }

    /// checkRepl checks that repl is well-formed content in the namespace
    /// scope of the open elements: it scans repl inside a wrapper element
    /// declaring every namespace in scope.
    pub(crate) fn check_repl(&self, repl: &str) -> Result<()> {
        if repl.is_empty() {
            return Ok(());
        }
        let mut b = String::from("<_");
        let mut seen = HashSet::new();
        for (attr, value) in self.frames.iter().rev().flat_map(|f| &f.decls) {
            if !seen.insert(*attr) {
                continue; // shadowed by an inner declaration
            }
            b.push(' ');
            b.push_str(attr);
            b.push_str("=\"");
            b.push_str(&ooxml_xmlscan::escape_attr(value, b'"'));
            b.push('"');
        }
        b.push('>');
        b.reserve_exact(repl.len() + "</_>".len()); // repl can be a whole sheet
        b.push_str(repl);
        b.push_str("</_>");
        ooxml_tree::check(b.as_bytes())
    }
}

/// spanErr returns an ErrSpan error stating the start or end of span s is misplaced.
fn span_err(s: Span, which: &str) -> gostd::Error {
    gostd::errorf!(wrap err_span();
        "{}: [{}, {}) {which} inside a node or outside the document element", err_span(), s.start, s.end)
}
