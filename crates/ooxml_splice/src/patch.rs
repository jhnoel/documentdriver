use crate::Text;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Span is a byte range [Start, End) of a part's original string. A span
/// with Start == End is an insertion point.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    pub start: i64,
    pub end: i64,
}

gostd::sentinel! {
    /// ErrOverlap is returned by Replace when a span overlaps a replacement
    /// already in the patch.
    pub fn err_overlap = "splice: span overlaps an earlier replacement"
}

/// Patch is a part's original string and the replacements made to it. The
/// zero value is not usable; call New.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Patch {
    pub(crate) orig: Text,
    /// by Start; insertions at one point in call order
    pub(crate) edits: RefCell<Vec<Edit>>,
    /// delta is Len() - len(orig).
    pub(crate) delta: Cell<i64>,
    /// checked is set when Check has passed and nothing changed since.
    pub(crate) checked: Cell<bool>,
    /// wellFormed says the caller proved orig a well-formed document
    /// (NewWellFormed): Check may stop once every span is placed.
    pub(crate) well_formed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Edit {
    pub span: Span,
    pub(crate) repl: Text,
}

/// New returns an empty patch over orig.
pub fn new(orig: impl Into<Text>) -> Rc<Patch> {
    Rc::new(Patch {
        orig: orig.into(),
        ..Patch::default()
    })
}

/// NewWellFormed is New over an original the caller has already proved
/// to be a well-formed XML document: it tokenised exactly these bytes in
/// full (tree.Scan, tree.Check or a parse) without an error. Check then
/// trusts the original past the last span and stops its scan there, so
/// a patch near the start of a large part costs the bytes up to its last
/// span, not the part. Passing an original that was not proved breaks
/// Check's promise.
pub fn new_well_formed(orig: impl Into<Text>) -> Rc<Patch> {
    Rc::new(Patch {
        orig: orig.into(),
        well_formed: true,
        ..Patch::default()
    })
}

impl Patch {
    /// Original returns the string the patch is over.
    pub fn original(&self) -> &str {
        &self.orig
    }

    /// Replace replaces the span [start, end) of the original with repl
    /// (start == end inserts repl at start; an empty repl deletes the span).
    /// A replacement equal to the bytes it replaces is dropped, so an
    /// identity write leaves the patch empty. Spans may be given in any
    /// order, but may not overlap one another (an insertion point may touch
    /// a span's ends; several insertions at one point keep their call
    /// order). Whether the span is a run of whole nodes and repl is
    /// well-formed content is proved by Check.
    pub fn replace(
        &self,
        start: i64,
        end: i64,
        repl: impl Into<Text>,
    ) -> std::result::Result<(), gostd::Error> {
        let n = self.orig.len() as i64;
        if start < 0 || end < start || end > n {
            return Err(gostd::errorf!(
                "splice: span [{start}, {end}) outside the original ({n} bytes)"
            ));
        }
        let repl = repl.into();
        if &self.orig.as_bytes()[start as usize..end as usize] == repl.as_bytes() {
            return Ok(());
        }
        let mut edits = self.edits.borrow_mut();
        // The first edit that starts after start, or at start with a
        // non-empty span (an insertion at start goes after the insertions
        // already there and before a replacement starting there).
        let i = edits.partition_point(|e| {
            e.span.start < start || (e.span.start == start && e.span.end <= e.span.start)
        });
        let overlap = |s: Span| {
            Err(
                gostd::errorf!(wrap err_overlap(); "{}: [{start}, {end}) and [{}, {})", err_overlap(), s.start, s.end),
            )
        };
        if let Some(prev) = i.checked_sub(1).map(|i| edits[i].span)
            && prev.end > start
        {
            return overlap(prev);
        }
        if let Some(next) = edits.get(i).map(|e| e.span)
            && (next.start < end || (start < end && next.start == start))
        {
            return overlap(next);
        }
        self.delta
            .set(self.delta.get() + repl.len() as i64 - (end - start));
        edits.insert(
            i,
            Edit {
                span: Span { start, end },
                repl,
            },
        );
        self.checked.set(false);
        Ok(())
    }

    /// Empty reports whether the patch changes nothing.
    pub fn empty(&self) -> bool {
        self.edits.borrow().is_empty()
    }

    /// Len returns the length in bytes of the patched result.
    #[allow(clippy::len_without_is_empty)] // empty is about the edits, not the length
    pub fn len(&self) -> i64 {
        self.orig.len() as i64 + self.delta.get()
    }

    /// Spans returns the spans of the original the patch replaces, in order.
    pub fn spans(&self) -> Vec<Span> {
        self.edits.borrow().iter().map(|e| e.span).collect()
    }

    /// WriteTo writes the patched result to w: the original between the
    /// spans, the replacements in their place, without a copy. It returns
    /// the number of bytes written.
    pub fn write_to(&self, w: &mut dyn std::io::Write) -> std::result::Result<i64, gostd::Error> {
        let edits = self.edits.borrow();
        let orig = self.orig.as_bytes();
        let mut at = 0;
        for e in edits.iter() {
            w.write_all(&orig[at..e.span.start as usize])?;
            w.write_all(e.repl.as_bytes())?;
            at = e.span.end as usize;
        }
        w.write_all(&orig[at..])?;
        Ok(self.len())
    }
}

impl Patch {
    /// String returns the patched result. It copies the whole part; WriteTo
    /// streams it instead.
    pub fn string(&self) -> String {
        let mut out = Vec::with_capacity(self.len() as usize);
        // Writing to a Vec never fails.
        let _ = self.write_to(&mut out);
        String::from_utf8(out)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
    }
}
