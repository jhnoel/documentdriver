use crate::*;
use std::cell::{Cell, RefCell};

/// Index is what one Scan of a worksheet learned, kept for the reader's
/// output and for P2's edit overlay. It is read-only once Scan returns.
///
/// Memory: 8 bytes per <row> (row number with the hidden flag, and the
/// byte offset of its start tag), plus O(merges + hyperlinks + shared
/// groups + array formulas + hidden column runs), and the byte spans of
/// the dataValidations, conditionalFormatting, autoFilter and extLst elements. Shared masters keep their formula text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Index {
    /// Dimension is dimension@ref as stored; HasDimension says the element
    /// and attribute were present.
    pub dimension: RefCell<String>,
    pub has_dimension: Cell<bool>,
    /// Ordered is false when a row came at or before a previous row's
    /// number (it was skipped and reported to ScanOptions.Problem).
    pub ordered: Cell<bool>,
    pub(crate) rows: RefCell<Vec<RowEntry>>,
    pub(crate) used: Cell<Bounds>,
    pub(crate) merges: RefCell<Vec<xlsx_formula::Range>>,
    pub(crate) hyperlinks: RefCell<Vec<Hyperlink>>,
    /// validations and extLsts are the byte spans of the top-level
    /// dataValidations and extLst elements (main namespace), in order.
    pub(crate) validations: RefCell<Vec<[i64; 2]>>,
    pub(crate) ext_lsts: RefCell<Vec<[i64; 2]>>,
    /// condFormats are the byte spans of the top-level
    /// conditionalFormatting elements (main namespace), in order.
    pub(crate) cond_formats: RefCell<Vec<[i64; 2]>>,
    /// autoFilters are the byte spans of the top-level autoFilter
    /// elements (main namespace), in order (autofilter.go).
    pub(crate) auto_filters: RefCell<Vec<[i64; 2]>>,
    pub(crate) hidden_cols: RefCell<Vec<[i64; 2]>>,
    pub(crate) styled_cols: RefCell<Vec<[i64; 2]>>,
    /// sized_cols and sized_rows are the runs of columns and rows whose size
    /// is set by hand (col@customWidth, row@customHeight).
    pub(crate) sized_cols: RefCell<Vec<Sized>>,
    pub(crate) sized_rows: RefCell<Vec<Sized>>,
    /// masters are the shared-formula masters in document order
    /// (append-only; RawCell.Master indexes it); shared maps an si to the
    /// index of its latest master.
    pub(crate) masters: RefCell<Vec<Master>>,
    pub(crate) shared: RefCell<std::collections::BTreeMap<i64, i64>>,
    pub(crate) anchors: RefCell<Vec<Anchor>>,
}

/// Sized is a run of rows or columns of one size set by hand.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Sized {
    pub from: i64,
    pub to: i64,
    /// size is a row's height in points, a column's width in characters.
    pub size: f64,
}

impl Eq for Sized {}

/// push_sized adds lines from..=to of the size stored as text to runs: to the
/// last run when it goes on with the same size, and not at all when the size
/// is not a number.
pub(crate) fn push_sized(runs: &RefCell<Vec<Sized>>, from: i64, to: i64, text: &str) {
    let Ok(size) = gostd::strconv::parse_float(text, 64) else {
        return;
    };
    if !size.is_finite() {
        return;
    }
    let mut runs = runs.borrow_mut();
    match runs.last_mut() {
        Some(run) if run.to == from - 1 && run.size == size => run.to = to,
        _ => runs.push(Sized { from, to, size }),
    }
}

/// clip_sized is the part of runs in lines from..=to.
fn clip_sized(runs: &[Sized], from: i64, to: i64) -> Vec<Sized> {
    let clipped = runs.iter().map(|run| Sized {
        from: run.from.max(from),
        to: run.to.min(to),
        ..*run
    });
    clipped.filter(|run| run.from <= run.to).collect()
}

/// rowEntry is one row: num holds the row number in its low 31 bits and
/// the hidden flag in its top bit; off is the byte offset of "<row".
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RowEntry {
    pub(crate) num: u32,
    pub(crate) off: u32,
}

pub(crate) const HIDDEN_BIT: u32 = 1 << 31;

impl RowEntry {
    /// row returns the row number encoded in e.
    pub(crate) fn row(self) -> i64 {
        i64::from(self.num & !HIDDEN_BIT)
    }

    /// isHidden reports whether e's hidden flag is set.
    pub(crate) fn is_hidden(self) -> bool {
        self.num & HIDDEN_BIT != 0
    }
}

/// Master is a shared formula group's master as the sheet stores it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Master {
    /// Row and Col are the master cell.
    pub row: i64,
    pub col: i64,
    /// Ref is the master's ref attribute (ok false when it does not parse;
    /// a child is still translated from the master).
    pub ref_: xlsx_formula::Range,
    pub ref_ok: bool,
    /// Text is the master's stored formula text.
    pub text: std::rc::Rc<str>,
    /// SI is the master's si: its children are the cells after it, in
    /// document order, with this si and no text, up to the next master
    /// with the same si.
    pub si: i64,
}

/// Anchor is an array formula's or a data table's anchor cell.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Anchor {
    /// Row and Col are the anchor cell (the cell carrying <f t="array"> or
    /// <f t="dataTable">).
    pub row: i64,
    pub col: i64,
    /// Ref is the area the formula fills, normalised (top-left to
    /// bottom-right). An anchor whose ref is absent or does not parse is
    /// not indexed.
    pub ref_: xlsx_formula::Range,
    /// Type is Array or DataTable.
    pub type_: FormulaType,
    /// CM is the anchor cell's cm attribute (0 when absent): the reader
    /// resolves it through xl/metadata.xml to tell a dynamic spill from a
    /// CSE array.
    pub cm: i64,
}

impl Index {
    /// Rows is the number of rows indexed (rows Scan skipped as out of order
    /// or outside the grid are not).
    pub fn rows(&self) -> i64 {
        self.rows.borrow().len() as i64
    }

    /// Row returns the i-th indexed row: its number, whether it is hidden,
    /// and the byte offset of its start tag in the scanned source.
    pub fn row(&self, i: i64) -> (i64, bool, i64) {
        let e = self.rows.borrow()[i as usize];
        (e.row(), e.is_hidden(), i64::from(e.off))
    }

    /// UsedRange is the bounding rectangle of the cells that are not Empty
    /// (style-only cells excluded, survey R13); ok is false when the sheet has
    /// none. It covers every row and column of the sheet, not only the band.
    pub fn used_range(&self) -> Option<(i64, i64, i64, i64)> {
        let u = self.used.get();
        u.ok.then_some((u.r1, u.c1, u.r2, u.c2))
    }

    /// HiddenRows returns the runs of hidden rows that intersect rows r1..r2,
    /// clipped to them, as [from, to] pairs in ascending order. Rows that are
    /// absent from the file are not hidden: a run is consecutive row numbers
    /// each with its own hidden <row>.
    pub fn hidden_rows(&self, r1: i64, r2: i64) -> Vec<[i64; 2]> {
        let mut out: Vec<[i64; 2]> = Vec::new();
        let rows = self.rows.borrow();
        let first = rows.partition_point(|e| e.row() < r1);
        for e in rows[first..].iter().take_while(|e| e.row() <= r2) {
            let r = e.row();
            if !e.is_hidden() {
                continue;
            }
            match out.last_mut() {
                Some(last) if last[1] == r - 1 => last[1] = r,
                _ => out.push([r, r]),
            }
        }
        out
    }

    /// HiddenCols returns the runs of hidden columns (cols/col@hidden) that
    /// intersect columns c1..c2, clipped to them, merged where they touch, in
    /// ascending order.
    pub fn hidden_cols(&self, c1: i64, c2: i64) -> Vec<[i64; 2]> {
        clip_runs(&self.hidden_cols.borrow(), c1, c2)
    }

    /// StyledCols returns the runs of columns with a format of their own
    /// (cols/col@style other than 0) that intersect columns c1..c2, clipped
    /// and merged as HiddenCols does.
    pub fn styled_cols(&self, c1: i64, c2: i64) -> Vec<[i64; 2]> {
        clip_runs(&self.styled_cols.borrow(), c1, c2)
    }

    /// sized_cols returns the runs of columns whose width is set by hand,
    /// clipped to columns c1..c2, in ascending order.
    pub fn sized_cols(&self, c1: i64, c2: i64) -> Vec<Sized> {
        clip_sized(&self.sized_cols.borrow(), c1, c2)
    }

    /// sized_rows returns the runs of rows whose height is set by hand,
    /// clipped to rows r1..r2, in ascending order.
    pub fn sized_rows(&self, r1: i64, r2: i64) -> Vec<Sized> {
        let rows = self.sized_rows.borrow();
        let first = rows.partition_point(|run| run.to < r1);
        let last = rows.partition_point(|run| run.from <= r2);
        clip_sized(&rows[first..last.max(first)], r1, r2)
    }
}

/// clipRuns clips sorted column runs to c1..c2 and merges those that
/// touch.
pub(crate) fn clip_runs(runs: &[[i64; 2]], c1: i64, c2: i64) -> Vec<[i64; 2]> {
    let mut out: Vec<[i64; 2]> = Vec::new();
    for run in runs {
        let (from, to) = (run[0].max(c1), run[1].min(c2));
        if from > to {
            continue;
        }
        match out.last_mut() {
            Some(last) if last[1] >= from.wrapping_sub(1) => last[1] = last[1].max(to),
            _ => out.push([from, to]),
        }
    }
    out
}

impl Index {
    /// Merges returns the merged ranges (mergeCells/mergeCell@ref that parse
    /// as a Cells range), normalised, in document order. The caller selects
    /// those that intersect what it reads.
    pub fn merges(&self) -> Vec<xlsx_formula::Range> {
        self.merges.borrow().clone()
    }

    /// Masters returns the shared-formula masters in document order. It is
    /// append-only during a scan: RawCell.Master is a 1-based index into it
    /// and stays valid. A master is a shared <f> with an si and a text.
    pub fn masters(&self) -> Vec<Master> {
        self.masters.borrow().clone()
    }

    /// with_masters calls f with the masters in document order, without the
    /// copy that masters makes. f must not scan into this index.
    pub fn with_masters<R>(&self, f: impl FnOnce(&[Master]) -> R) -> R {
        f(&self.masters.borrow())
    }

    /// Master returns the latest master of shared group si read so far. After
    /// Scan returns that is the last one in the sheet. A reader resolving a
    /// child uses RawCell.Master instead: an si may be reused (a later master
    /// with the same si, even in the same row), and only the master in effect
    /// at the child's position is right.
    pub fn master(&self, si: i64) -> Option<Master> {
        let i = *self.shared.borrow().get(&si)?;
        self.masters.borrow().get(i as usize).cloned()
    }

    /// master_at returns the master that a RawCell.master of i names (1-based),
    /// sharing its text.
    pub fn master_at(&self, i: i64) -> Option<Master> {
        let i = usize::try_from(i).ok()?.checked_sub(1)?;
        self.masters.borrow().get(i).cloned()
    }

    /// Anchors returns the array and data-table anchors in document order;
    /// RawCell.In is a 1-based index into it.
    pub fn anchors(&self) -> Vec<Anchor> {
        self.anchors.borrow().clone()
    }

    /// anchor_at returns the anchor that a RawCell.in_ of i names (1-based),
    /// without the copy of every anchor that anchors makes.
    pub fn anchor_at(&self, i: i64) -> Option<Anchor> {
        let i = usize::try_from(i).ok()?.checked_sub(1)?;
        self.anchors.borrow().get(i).copied()
    }
}
