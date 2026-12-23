use crate::*;
use ooxml_tree::{ScanNode, ScanVisitor};
use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;
use xlsx_formula::{MAX_COLS, MAX_ROWS};

gostd::sentinel! {
    /// ErrStopRows is returned by ScanOptions.Row to end the band: Scan hands
    /// over no more rows but finishes the pass, so the Index is complete (used
    /// range, merges, hidden rows and the rest). It is never returned by Scan.
    pub fn err_stop_rows = "sheet: no more rows wanted"
}

gostd::sentinel! {
    /// ErrNotWorksheet is returned by Scan when the part's root element is not
    /// a SpreadsheetML worksheet (a chartsheet, a dialogsheet, a macrosheet,
    /// or anything else).
    pub fn err_not_worksheet = "sheet: the part is not a worksheet"
}

/// Problem is a class of content Scan skipped.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Problem(pub u8);

/// ProblemOrder: a row whose number is at or before the previous
/// row's, or a cell whose column is at or before the previous cell's in
/// its row. The row (with its cells) or the cell is skipped.
pub const PROBLEM_ORDER: Problem = Problem(1);

/// ProblemGrid: a row or cell whose r does not parse, is outside the
/// grid, or (for a cell) names another row. Skipped.
pub const PROBLEM_GRID: Problem = Problem(2);
/// ProblemMerge: a merge whose ref does not parse as an area. Skipped.
pub const PROBLEM_MERGE: Problem = Problem(3);

/// ScanOptions say which rows Scan hands over and where problems go.
#[derive(Clone, Default)]
pub struct ScanOptions<'a> {
    /// From and To are the band: the rows handed to Row, 1-based and
    /// inclusive. When To is 0 or Row is nil no row is handed over and
    /// Scan only builds the Index.
    pub from: i64,
    pub to: i64,
    /// ColFrom and ColTo are the columns kept in Row.Cells, 1-based and
    /// inclusive; 0 and 0 keep all. Cells outside them still count for the
    /// Index (used range, anchors, shared masters).
    pub col_from: i64,
    pub col_to: i64,
    /// Row receives each row of the band that holds at least one kept
    /// cell, in document order (hidden rows are listed by
    /// Index.HiddenRows, whether or not they hold cells). Returning ErrStopRows ends the band;
    /// any other error stops Scan, which returns it.
    pub row: Option<Rc<dyn Fn(&Row) -> std::result::Result<(), gostd::Error> + 'a>>,
    /// Problem, when set, is told of each skipped row (col 0) or cell,
    /// with a short detail without document text. Merges report row 0.
    pub problem: Option<Rc<dyn Fn(Problem, i64, i64, &str) + 'a>>,
    /// SkimAfterBand reads the rows after To (unless Row ended the band
    /// with ErrStopRows) with the allocation-free xmlscan lexer instead of
    /// the tokenizer, only for the cells they hold, then tokenizes the
    /// rest of the part after sheetData as usual. The Index is then
    /// complete in Dimension, UsedRange, Merges, Hyperlinks,
    /// HiddenCols, StyledCols and the validation, extension list,
    /// conditional format and autoFilter spans; Rows, Row, HiddenRows,
    /// Masters, Master, Anchors and Ordered cover only the rows up to the
    /// first row after the band, and Problem is not told of anything in
    /// the rows after it. The rows after the band are not proved well
    /// formed (end tags are matched by depth, not by name). For a caller
    /// that wants the band's cells and the sheet's units, of a part
    /// already proved well formed. A namespace declaration in the rows
    /// after the band makes Scan tokenize the whole part again, without
    /// Row or Problem, and return that pass's Index.
    pub skim_after_band: bool,
}

gostd::sentinel! {
    /// errBandDone ends the tokenized part of a SkimAfterBand scan.
    pub(crate) fn err_band_done = "sheet: band done"
}

/// Scan reads the worksheet src in one streaming pass (tree.ScanString;
/// no tree is built) and returns its Index, handing the band's rows to
/// opt.Row on the way.
///
/// Errors: a *tree.SyntaxError (or another tokenizer error) when src is
/// not well-formed XML, ErrNotWorksheet when its root is not a
/// worksheet, or the error opt.Row returned. Malformed content inside a
/// well-formed sheet is never an error: it is skipped and reported to
/// opt.Problem.
///
/// Cost: one tokenizer pass over src, whatever the band; memory as the
/// package doc says. Rows after the band are still tokenized (merges and
/// the used range come after them), but their cells are not kept; with
/// SkimAfterBand they are lexed without allocating instead.
pub fn scan(src: &str, opt: &ScanOptions) -> std::result::Result<Rc<Index>, gostd::Error> {
    if src.len() > u32::MAX as usize {
        return Err(gostd::errorf!(
            "sheet: part of {} bytes exceeds the 4 GiB offset range",
            src.len()
        ));
    }
    let mut s = Scanner::over(opt);
    match ooxml_tree::scan_borrowed(src, &mut s) {
        Err(err) if err.is(&err_band_done()) => {
            return match s.skim(src)? {
                Some(ix) => Ok(ix),
                None => scan(src, &ScanOptions::default()),
            };
        }
        other => other?,
    }
    s.finish()
}

/// scan_small is scan for a small synthesised worksheet (one cell being
/// edited). SkimAfterBand is not used.
pub fn scan_small(src: &str, opt: &ScanOptions) -> std::result::Result<Rc<Index>, gostd::Error> {
    let mut s = Scanner::over(&ScanOptions {
        skim_after_band: false,
        ..opt.clone()
    });
    ooxml_tree::scan_borrowed(src, &mut s)?;
    s.finish()
}

/// worksheet
pub(crate) const D_ROOT: usize = 1;

/// dimension, cols, sheetData, mergeCells, ...
pub(crate) const D_PART: usize = 2;

/// row, col, mergeCell
pub(crate) const D_ROW: usize = 3;

/// c
pub(crate) const D_CELL: usize = 4;

/// v, f, is
pub(crate) const D_VALUE: usize = 5;

/// is/t, is/r
pub(crate) const D_RUN: usize = 6;

/// is/r/t
pub(crate) const D_RUN_T: usize = 7;

/// MAX_KEPT is the largest buffer of a cell kept for a later one, in bytes.
const MAX_KEPT: usize = 256;

/// collect is which field character data goes to.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Collect {
    #[default]
    CNone = 0,
    CV = 1,
    CF = 2,
    CIS = 3,
}

#[derive(Clone, Default)]
pub(crate) struct Scanner<'o, 'a> {
    pub(crate) opt: ScanOptions<'o>,
    pub(crate) ix: Rc<Index>,
    pub(crate) ns: ooxml_tree::ScanStack<'a>,
    pub(crate) frames: Vec<Frame<'a>>,
    /// skip counts open elements inside a subtree being ignored.
    pub(crate) skip: i64,
    /// the root is a main-namespace worksheet
    pub(crate) root: bool,
    /// The current row.
    pub(crate) row: Row,
    pub(crate) row_open: bool,
    /// the row is in the band and the band is not stopped
    pub(crate) emit: bool,
    /// the band is over (ErrStopRows, or no band)
    pub(crate) stopped: bool,
    /// rootAt is where the root's start tag begins; skimAt where the
    /// first row after the band begins (SkimAfterBand); shift is added to
    /// the offsets of what the tail pass of a skim records.
    pub(crate) root_at: i64,
    pub(crate) skim_at: i64,
    pub(crate) shift: i64,
    pub(crate) last_row: i64,
    pub(crate) last_col: i64,
    /// The current cell.
    pub(crate) cell: RawCell,
    pub(crate) cell_open: bool,
    /// the cell's column is kept
    pub(crate) keep: bool,
    pub(crate) into: Collect,
    /// pool holds the cells of the rows before, for their buffers.
    pub(crate) pool: Vec<RawCell>,
    pub(crate) act: ActiveSet,
}

impl<'a> ScanVisitor<'a> for Scanner<'_, 'a> {
    fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.end(n)
    }
    fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.leaf(n)
    }
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.start(n)
    }
}

impl<'o> Scanner<'o, '_> {
    /// over returns a scanner that has read nothing yet.
    fn over(opt: &ScanOptions<'o>) -> Self {
        let ix = Rc::new(Index {
            ordered: Cell::new(true),
            ..Default::default()
        });
        let mut s = Scanner {
            opt: opt.clone(),
            ix: ix.clone(),
            ..Default::default()
        };
        s.row.index = Some(ix);
        if opt.row.is_none() || opt.to == 0 {
            s.stopped = true;
        }
        s
    }

    /// finish returns the index of the scanned worksheet.
    pub(crate) fn finish(self) -> std::result::Result<Rc<Index>, gostd::Error> {
        if !self.root {
            return Err(err_not_worksheet());
        }
        self.ix.hidden_cols.borrow_mut().sort_by_key(|run| run[0]);
        self.ix.styled_cols.borrow_mut().sort_by_key(|run| run[0]);
        self.ix.sized_cols.borrow_mut().sort_by_key(|run| run.from);
        Ok(self.ix)
    }
}

impl<'a> Scanner<'_, 'a> {
    /// Start handles a start-tag event, updating the scan state and returning any row or cell error.
    pub fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.ns.push(n);
        let local = n.local();
        let outer = self.frames.last().map(|parent| parent.default_main);
        let (main, default_main) = xlsx_sml::main_scope(&self.ns, n, outer, xlsx_sml::is_main);
        self.frames.push(Frame {
            local,
            main,
            skipped: self.skip > 0,
            default_main,
        });
        if self.skip > 0 {
            self.skip += 1;
            return Ok(());
        }
        if !main {
            return self.skip_this();
        }
        let d = self.frames.len();
        let parent = if d >= 2 { self.frames[d - 2].local } else { "" };
        match (d, local) {
            (D_ROOT, "worksheet") => {
                self.root = true;
                self.root_at = n.span().0;
            }
            (D_PART, "dimension") => {
                let ref_ = n.attr("ref");
                self.ix.has_dimension.set(ref_.is_some());
                self.ix
                    .dimension
                    .replace(ref_.unwrap_or_default().into_owned());
                return self.skip_this();
            }
            (D_PART, "sheetData" | "cols" | "mergeCells" | "hyperlinks") => {}
            (D_PART, _) => return self.skip_this(),
            (D_ROW, "row") if parent == "sheetData" => return self.start_row(n),
            (D_ROW, "col") if parent == "cols" => {
                self.col(n);
                return self.skip_this();
            }
            (D_ROW, "mergeCell") if parent == "mergeCells" => {
                self.merge(n);
                return self.skip_this();
            }
            (D_ROW, "hyperlink") if parent == "hyperlinks" => {
                let link = hyperlink_of(&self.ns, n);
                self.ix.hyperlinks.borrow_mut().push(link);
                return self.skip_this();
            }
            (D_CELL, "c") => return self.start_cell(n),
            (D_VALUE, "v") => {
                self.into = Collect::CV;
                self.cell.has_v = true;
                self.cell.v.clear();
            }
            (D_VALUE, "f") => {
                self.into = Collect::CF;
                self.start_formula(n);
            }
            (D_VALUE, "is") => {
                self.cell.has_is = true;
                self.cell.is.clear();
                self.cell.rich = false;
            }
            (D_RUN, "t") if parent == "is" => self.into = Collect::CIS,
            (D_RUN_T, "t") if parent == "r" => self.into = Collect::CIS,
            (D_RUN, "r") if parent == "is" => self.cell.rich = true,
            // Anything else: another root, a part element read nowhere, the
            // text of <v> or <f> holding elements, rPh, rPr, phoneticPr, an
            // extension list. Its subtree is ignored.
            _ => return self.skip_this(),
        }
        Ok(())
    }

    /// skipThis marks the element just pushed as the root of an ignored
    /// subtree.
    pub(crate) fn skip_this(&mut self) -> std::result::Result<(), gostd::Error> {
        if let Some(f) = self.frames.last_mut() {
            f.skipped = true;
        }
        self.skip = 1;
        Ok(())
    }

    /// End handles an end-tag event, closing the current row, cell, or value element and returning any row error.
    pub fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        let d = self.frames.len();
        let Some(f) = self.frames.pop() else {
            return Ok(());
        };
        if d == D_PART && f.main && self.root {
            let spans = match f.local {
                "extLst" => Some(&self.ix.ext_lsts),
                "conditionalFormatting" => Some(&self.ix.cond_formats),
                "autoFilter" => Some(&self.ix.auto_filters),
                "dataValidations" => Some(&self.ix.validations),
                _ => None,
            };
            if let Some(spans) = spans {
                let (start, end) = n.span();
                spans
                    .borrow_mut()
                    .push([start + self.shift, end + self.shift]);
            }
        }
        self.ns.pop();
        if self.skip > 0 {
            self.skip -= 1;
            return Ok(());
        }
        match d {
            D_ROW if self.row_open => return self.end_row(),
            D_CELL if self.cell_open => self.end_cell(),
            D_VALUE | D_RUN | D_RUN_T => self.into = Collect::CNone,
            _ => {}
        }
        Ok(())
    }

    /// Leaf adds a text node to the current value, formula, or inline-string accumulator.
    pub fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        if self.skip > 0 || self.into == Collect::CNone || !is_text(n) {
            return Ok(());
        }
        // The texts of a cell nobody receives are not copied; a shared
        // master's formula goes to the Index whatever the band.
        match self.into {
            Collect::CV if self.keep => self.cell.v.push_str(&n.data()),
            Collect::CF if self.keep || self.cell.f.type_ == FormulaType::Shared => {
                self.cell.f.text.push_str(&n.data())
            }
            Collect::CIS if self.keep => self.cell.is.push_str(&n.data()),
            _ => {}
        }
        Ok(())
    }

    /// problem reports a skipped item to the Problem callback, when one is set.
    pub(crate) fn problem(&self, p: Problem, row: i64, col: i64, detail: &str) {
        if let Some(problem) = &self.opt.problem {
            problem(p, row, col, detail);
        }
    }

    /// startRow indexes a new row and prepares it for cells, skipping invalid or out-of-order rows.
    pub(crate) fn start_row(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        let mut num = self.last_row + 1;
        let (mut hidden, mut custom, mut styled) = (false, false, false);
        let (mut height, mut by_hand) = (None, false);
        for (name, value) in n.attrs_seq() {
            match name {
                "r" => match xlsx_sml::parse_index(&value) {
                    Some(r) if (1..=MAX_ROWS).contains(&r) => num = r,
                    _ => {
                        self.problem(
                            PROBLEM_GRID,
                            0,
                            0,
                            "row number does not parse or is outside the grid",
                        );
                        return self.skip_this();
                    }
                },
                "hidden" => hidden = on(&value),
                "customFormat" => custom = on(&value),
                "ht" => height = Some(value),
                "customHeight" => by_hand = on(&value),
                "s" => styled = !value.is_empty() && value != "0",
                _ => {}
            }
        }
        if num > MAX_ROWS {
            self.problem(PROBLEM_GRID, num, 0, "row is past the last row of the grid");
            return self.skip_this();
        }
        if num <= self.last_row {
            self.ix.ordered.set(false);
            self.problem(
                PROBLEM_ORDER,
                num,
                0,
                &format!("row comes after row {}", self.last_row),
            );
            return self.skip_this();
        }
        let start = n.span().0;
        if self.opt.skim_after_band && !self.stopped && num > self.opt.to {
            self.skim_at = start;
            return Err(err_band_done());
        }
        let mut e = RowEntry {
            num: num as u32,
            off: (start + self.shift) as u32,
        };
        if hidden {
            e.num |= HIDDEN_BIT;
        }
        self.ix.rows.borrow_mut().push(e);
        if let Some(height) = height.filter(|_| by_hand) {
            push_sized(&self.ix.sized_rows, num, num, &height);
        }
        (self.last_row, self.last_col) = (num, 0);
        self.act.advance(num);
        (self.row.num, self.row.hidden, self.row.styled) = (num, hidden, custom && styled);
        self.pool.append(&mut self.row.cells);
        self.row_open = true;
        self.emit = !self.stopped && num >= self.opt.from && num <= self.opt.to;
        Ok(())
    }

    /// endRow closes the current row and delivers it to the Row callback, if any.
    pub(crate) fn end_row(&mut self) -> std::result::Result<(), gostd::Error> {
        self.row_open = false;
        if !self.emit || self.row.cells.is_empty() {
            return Ok(());
        }
        let Some(row) = &self.opt.row else {
            return Ok(());
        };
        if let Err(err) = row(&self.row) {
            if err.is(&err_stop_rows()) {
                self.stopped = true;
                return Ok(());
            }
            return Err(err);
        }
        Ok(())
    }

    /// new_cell returns the cell after the last one of the row, empty, with
    /// the buffers of a cell of an earlier row.
    fn new_cell(&mut self) -> RawCell {
        let old = self.pool.pop().unwrap_or_default();
        let empty = |mut s: String| {
            s.clear();
            s.shrink_to(MAX_KEPT);
            s
        };
        RawCell {
            row: self.row.num,
            col: self.last_col + 1,
            sok: true,
            t: empty(old.t),
            v: empty(old.v),
            is: empty(old.is),
            f: Formula {
                text: empty(old.f.text),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// startCell begins a cell, validating its address and recording its attributes, or skips a bad cell.
    pub(crate) fn start_cell(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        if !self.row_open {
            return self.skip_this();
        }
        let mut c = self.new_cell();
        let mut has_r = false;
        let mut t = Cow::Borrowed("");
        for (name, value) in n.attrs_seq() {
            match name {
                "r" => {
                    let Some(ref_) = xlsx_formula::parse_cell(&value) else {
                        self.problem(PROBLEM_GRID, self.row.num, 0, "cell address does not parse");
                        return self.skip_this();
                    };
                    (c.row, c.col, has_r) = (ref_.row, ref_.col, true);
                }
                "t" => t = value,
                "s" => {
                    let s = xlsx_sml::parse_index(&value);
                    (c.s, c.sok) = (s.unwrap_or(0), s.is_some());
                }
                "cm" => c.cm = positive(&value),
                "vm" => c.vm = positive(&value),
                _ => {}
            }
        }
        if has_r && c.row != self.row.num {
            self.problem(
                PROBLEM_GRID,
                self.row.num,
                c.col,
                &format!("cell address names row {}", c.row),
            );
            return self.skip_this();
        }
        if c.col < 1 || c.col > MAX_COLS {
            self.problem(
                PROBLEM_GRID,
                self.row.num,
                0,
                "cell is past the last column of the grid",
            );
            return self.skip_this();
        }
        if c.col <= self.last_col {
            let last = xlsx_formula::column_name(self.last_col);
            self.problem(
                PROBLEM_ORDER,
                c.row,
                c.col,
                &format!("cell comes after column {last}"),
            );
            return self.skip_this();
        }
        self.last_col = c.col;
        self.keep = self.emit
            && (self.opt.col_from == 0 && self.opt.col_to == 0
                || c.col >= self.opt.col_from && c.col <= self.opt.col_to);
        if self.keep {
            c.t.push_str(&t);
        }
        self.cell = c;
        self.cell_open = true;
        Ok(())
    }

    /// startFormula records a cell's formula type and attributes and resets its text accumulator.
    pub(crate) fn start_formula(&mut self, n: ScanNode<'a>) {
        let mut text = std::mem::take(&mut self.cell.f.text);
        text.clear();
        let mut f = Formula {
            present: true,
            text,
            ..Default::default()
        };
        for (name, value) in n.attrs_seq() {
            match name {
                "t" => {
                    f.type_ = match &*value {
                        "" | "normal" => FormulaType::Normal,
                        "shared" => FormulaType::Shared,
                        "array" => FormulaType::Array,
                        "dataTable" => FormulaType::DataTable,
                        _ => FormulaType::UnknownType,
                    }
                }
                "ref" => f.ref_ = value.into_owned(),
                "si" => {
                    let si = xlsx_sml::parse_shared_index(&value);
                    (f.si, f.siok) = (si.unwrap_or(0), si.is_some());
                }
                "dt2D" => f.dt2_d = on(&value),
                "dtr" => f.dtr = on(&value),
                "r1" => f.r1 = value.into_owned(),
                "r2" => f.r2 = value.into_owned(),
                _ => {}
            }
        }
        self.cell.f = f;
    }

    /// endCell closes the current cell, indexing its shared master or anchor and its used range.
    pub(crate) fn end_cell(&mut self) {
        self.cell_open = false;
        let c = &mut self.cell;
        if c.f.present {
            match c.f.type_ {
                // Resolved here, in document order, not in the row callback: a
                // later master reusing the si in this row must not capture an
                // earlier child.
                FormulaType::Shared if c.f.siok => {
                    if !c.f.text.is_empty() {
                        let area = xlsx_formula::parse_area(&c.f.ref_);
                        let mut masters = self.ix.masters.borrow_mut();
                        self.ix
                            .shared
                            .borrow_mut()
                            .insert(c.f.si, masters.len() as i64);
                        masters.push(Master {
                            row: c.row,
                            col: c.col,
                            ref_: area.unwrap_or_default(),
                            ref_ok: area.is_some(),
                            text: c.f.text.as_str().into(),
                            si: c.f.si,
                        });
                    }
                    if let Some(i) = self.ix.shared.borrow().get(&c.f.si) {
                        c.master = i + 1;
                    }
                }
                FormulaType::Array | FormulaType::DataTable => {
                    if let Some(ref_) = xlsx_formula::parse_area(&c.f.ref_) {
                        let a = Anchor {
                            row: c.row,
                            col: c.col,
                            ref_,
                            type_: c.f.type_,
                            cm: c.cm,
                        };
                        self.ix.anchors.borrow_mut().push(a);
                        self.act.anchors.push(a);
                        self.act.join(self.act.anchors.len() as i64 - 1);
                    }
                }
                _ => {}
            }
        } else if !self.act.by_col.is_empty() {
            c.in_ = self.act.lookup(c.row, c.col);
        }
        if !c.empty() {
            self.ix.use_cell(c.row, c.col);
        }
        if self.keep {
            self.row.cells.push(std::mem::take(c));
        }
    }

    /// col records the hidden and the styled column range of a cols/col
    /// element, clamped to the grid.
    pub(crate) fn col(&self, n: ScanNode<'a>) {
        let (Some(lo), Some(hi)) = (
            xlsx_sml::parse_index(&attr(n, "min")),
            xlsx_sml::parse_index(&attr(n, "max")),
        ) else {
            return;
        };
        let (lo, hi) = (lo.max(1), hi.min(MAX_COLS));
        if lo > hi {
            return;
        }
        if on(&attr(n, "hidden")) {
            self.ix.hidden_cols.borrow_mut().push([lo, hi]);
        }
        if on(&attr(n, "customWidth")) {
            push_sized(&self.ix.sized_cols, lo, hi, &attr(n, "width"));
        }
        let style = attr(n, "style");
        if !style.is_empty() && style != "0" {
            self.ix.styled_cols.borrow_mut().push([lo, hi]);
        }
    }

    /// merge records a mergeCell element's ref as a merged range, reporting an unparsable ref.
    pub(crate) fn merge(&self, n: ScanNode<'a>) {
        match xlsx_formula::parse_area(&attr(n, "ref")) {
            Some(r) => self.ix.merges.borrow_mut().push(r),
            None => self.problem(
                PROBLEM_MERGE,
                0,
                0,
                "merged range does not parse as an area",
            ),
        }
    }
}

/// attr returns the named attribute's value, or an empty string when it is absent.
pub(crate) fn attr<'a>(n: ScanNode<'a>, name: &str) -> Cow<'a, str> {
    n.attr(name).unwrap_or_default()
}

/// positive is a positive integer attribute, or 0.
pub(crate) fn positive(s: &str) -> i64 {
    xlsx_sml::parse_index(s).unwrap_or(0)
}

/// Head reads only the start of worksheet src, up to sheetData, and
/// returns its stored dimension@ref (ok false when there is none). It is
/// what the workbook summary needs of each sheet, without tokenizing the
/// cells. The error is the tokenizer's for malformed XML before sheetData,
/// or ErrNotWorksheet.
pub fn head(src: &str) -> std::result::Result<Option<String>, gostd::Error> {
    let h = read_head(src)?;
    Ok(h.has_dimension.then_some(h.dimension))
}

/// HeadInfo is what ReadHead finds before sheetData: the stored
/// dimension and the first sheetView's pane, as stored (the caller
/// derives facts from them).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeadInfo {
    /// Dimension is dimension@ref; HasDimension whether there is one.
    pub dimension: String,
    pub has_dimension: bool,
    /// View is true when the worksheet has a sheetView (the first one
    /// inside sheetViews); ViewTopLeft its topLeftCell ("" when absent).
    pub view: bool,
    pub view_top_left: String,
    /// Pane is true when that sheetView has a pane; XSplit, YSplit and
    /// PaneState are its attributes as stored ("" when absent).
    pub pane: bool,
    pub x_split: String,
    pub y_split: String,
    pub pane_state: String,
}

/// ReadHead reads only the start of worksheet src, up to sheetData: the
/// stored dimension and the first sheetView's topLeftCell and pane. The
/// error is the tokenizer's for malformed XML before sheetData, or
/// ErrNotWorksheet.
pub fn read_head(src: &str) -> std::result::Result<HeadInfo, gostd::Error> {
    let mut h = HeadScanner::default();
    if let Err(err) = ooxml_tree::scan_borrowed(src, &mut h)
        && !err.is(&err_head_done())
    {
        return Err(err);
    }
    if !h.root {
        return Err(err_not_worksheet());
    }
    Ok(h.info)
}

gostd::sentinel! {
    pub(crate) fn err_head_done = "sheet: head read"
}

/// headScanner is ReadHead's visitor.
#[derive(Clone, Debug, Default)]
pub(crate) struct HeadScanner<'a> {
    pub(crate) ns: ooxml_tree::ScanStack<'a>,
    pub(crate) frames: Vec<Frame<'a>>,
    pub(crate) skip: i64,
    pub(crate) root: bool,
    pub(crate) info: HeadInfo,
}

impl<'a> ScanVisitor<'a> for HeadScanner<'a> {
    fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.end(n)
    }
    fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.leaf(n)
    }
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.start(n)
    }
}

impl<'a> HeadScanner<'a> {
    /// Start handles a start-tag event, seeking the worksheet root, dimension, or sheetData.
    pub fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.ns.push(n);
        let local = n.local();
        let main = xlsx_sml::is_main(self.ns.space(n));
        self.frames.push(Frame {
            local,
            main,
            skipped: self.skip > 0,
            ..Default::default()
        });
        if self.skip > 0 {
            self.skip += 1;
            return Ok(());
        }
        let d = self.frames.len();
        let parent = if d >= 2 { self.frames[d - 2].local } else { "" };
        match (d, local) {
            (D_ROOT, "worksheet") if main => {
                self.root = true;
                return Ok(());
            }
            (D_PART, "dimension") if main => {
                let ref_ = n.attr("ref");
                self.info.has_dimension = ref_.is_some();
                self.info.dimension = ref_.unwrap_or_default().into_owned();
                return Ok(());
            }
            (D_PART, "sheetData") if main => return Err(err_head_done()),
            (D_ROOT, _) => return Err(err_head_done()),
            // Descend: the first sheetView and its pane are read.
            (D_PART, "sheetViews") if main => return Ok(()),
            (D_ROW, "sheetView") if main && parent == "sheetViews" && !self.info.view => {
                self.info.view = true;
                self.info.view_top_left = attr(n, "topLeftCell").into_owned();
                return Ok(());
            }
            (D_CELL, "pane") if main && parent == "sheetView" && !self.info.pane => {
                self.info.pane = true;
                self.info.x_split = attr(n, "xSplit").into_owned();
                self.info.y_split = attr(n, "ySplit").into_owned();
                self.info.pane_state = attr(n, "state").into_owned();
            }
            _ => {}
        }
        self.frames[d - 1].skipped = true;
        self.skip = 1;
        Ok(())
    }

    /// End handles an end-tag event, popping the current frame and namespace.
    pub fn end(&mut self, _: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.frames.pop();
        self.ns.pop();
        if self.skip > 0 {
            self.skip -= 1;
        }
        Ok(())
    }

    /// Leaf ignores a leaf node and returns nil.
    pub fn leaf(&mut self, _: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        Ok(())
    }
}

/// on reports whether an xsd:boolean attribute is true.
fn on(value: &str) -> bool {
    value == "1" || value == "true"
}

impl Index {
    /// use_cell grows the used range to hold a cell.
    pub(crate) fn use_cell(&self, row: i64, col: i64) {
        let mut used = self.used.get();
        used.add(row, col);
        self.used.set(used);
    }
}

#[cfg(test)]
#[path = "scan_test.rs"]
mod tests;
