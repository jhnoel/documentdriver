use crate::resolve::Target;
use crate::*;
use gostd::Result;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use xlsx_formula::{MAX_COLS, MAX_ROWS, RangeKind};
use xlsx_model::{Entry, View};
use xlsx_sheet::SheetBox;

/// CellsRequest is a cell read's flags.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellsRequest {
    /// Range is --range ("" when absent); Sheet is --sheet ("" when
    /// absent). At least one is set.
    pub range: String,
    pub sheet: String,
    /// View is --view (default model.ViewCells).
    pub view: View,
    /// Limit is the most cells to return; 0 is no limit. internal/xlsx/cli passes
    /// DefaultLimit when --limit is absent.
    pub limit: i64,
    /// Group is --group: shared-formula groups as Groups (formulas view
    /// only; internal/xlsx/cli refuses it with another view: usage, path --group).
    pub group: bool,
    /// Styles is --detail styles: the stored cells' formats as Styles
    /// regions.
    pub styles: bool,
    /// CellsOnly is for apply's changed units, read back from a package
    /// the commit gate has just scanned in full: only Cells, Truncated,
    /// View, Groups, Hidden and what Styles asks for are filled (no Range,
    /// UsedRange, lists or notes). The cells and the cut are the full read's: --limit counts
    /// the units that begin in the rows read too (ruling B53), so the
    /// scan of an area or rows range lexes the rows after the band only
    /// for the used range and tokenizes the units stored after them
    /// (sheet.ScanOptions.SkimAfterBand).
    pub cells_only: bool,
}

/// Cells is `xlsx read <file> --sheet S` and `--range R`.
///
/// Steps: openBook; resolve; SheetText (unreadable_target on error); one
/// sheet.Scan with the band r1..r2 and columns c1..c2 of the target (the
/// whole sheet when target.whole), converting each handed row's cells
/// with converter.entry and adding those Shown in the view to Cells.
/// Then, from the Index: Range and UsedRange; merges and hyperlinks
/// (Book.hyperlinks) that intersect the rectangle, and hidden rows and
/// columns clipped to it (HiddenRows, HiddenCols), where for a whole sheet
/// the rectangle is the whole grid, used range or not; data validations
/// (Book.validations) and conditional formats (Book.condFormats) with a
/// cell in it (likewise the whole grid for a whole sheet), and the
/// notes. sheet.Scan's Problems become NoteOrder and
/// NoteGrid notes (AddCell for cells, Add at the row for rows).
///
/// Limit (decision 6): rows are added whole. Before adding a row, its
/// Shown entries are counted; when at least one cell was already added
/// and the total would pass Limit, the read stops at that row
/// (sheet.ErrStopRows): Truncated.Next is the rest of the range from that
/// row (Truncated's rules), and a NoteTruncated note at the range says
/// "read stopped after N cells at --limit; read Next for the rest". A
/// first row larger than Limit is added whole (a read always progresses).
/// Limit 0 is no limit.
///
/// Units (ruling B53): the scan's cut counts cells only; after it, the
/// unit lists (merges, hyperlinks, validations, conditional formats) over
/// the page are built once with their areas, each unit counted at the
/// row of its first cell when that row is in the page (pageUnits.
/// startLoads, one sort), and cutRows walks the scanned rows' marks and
/// those rows together against Limit and the output budget, which may
/// move the cut earlier: the cells, styles and groups of the rows from
/// the cut are taken back (CellMap.truncate, styler and grouper finish),
/// the lists keep the units that meet the rows returned, Truncated.Next
/// runs to the last row a cell or a unit still reaches (and, for a whole
/// sheet, over the columns they span), and the note says, as "read
/// stopped at row R of N after C cells at --limit: K of T merges listed;
/// read Next for the rest", how many of each cut list were given.
///
/// --group (formulas view): every shared-formula group whose members
/// inside the range number two or more and fill a rectangle becomes one
/// Group (At the rectangle, F the formula of its top-left member); its
/// cells are left out of Cells. This needs the group's members before
/// writing them, so with Group the reader hands each shared-formula cell
/// to a grouper instead of CellMap, and the grouper writes, after the
/// scan, the groups and the cells it did not group (O(shared cells)
/// extra; only in this opt-in view). See grouper.
///
/// The checkpoint "cells scanned" is marked after the scan, with the
/// sheet text, the Index and the output alive.
///
/// Errors: doc.go's; a non-worksheet target is the empty read of
/// resolve.
pub fn cells(
    input: &(impl opc::Input + ?Sized),
    req: &CellsRequest,
    opt: &Options,
) -> Result<CellsResult> {
    let b = open_book(&input.shared(), opt)?;
    let res = read_cells(&b, req, opt);
    b.close();
    res
}

/// CellsReader reads several ranges of one package, which it opens once:
/// what cells returns for each, but for Notes, which also hold those of the
/// reads before. It holds the text of one sheet at a time.
pub struct CellsReader<'a> {
    input: Rc<Vec<u8>>,
    pub(crate) opt: &'a Options,
    book: OnceCell<Rc<Book>>,
}

impl<'a> CellsReader<'a> {
    /// new returns the reader of input; nothing is opened yet.
    pub fn new(input: &(impl opc::Input + ?Sized), opt: &'a Options) -> CellsReader<'a> {
        CellsReader {
            input: input.shared(),
            opt,
            book: OnceCell::new(),
        }
    }

    /// cells reads req. A read that fails is made again on its own, so that
    /// neither the limits an earlier read used up nor its error count.
    pub fn cells(&self, req: &CellsRequest) -> Result<CellsResult> {
        read_cells(self.open()?, req, self.opt).or_else(|_| cells(&self.input, req, self.opt))
    }

    /// open returns the package, opened on the first call.
    pub(crate) fn open(&self) -> Result<&Rc<Book>> {
        if let Some(b) = self.book.get() {
            return Ok(b);
        }
        let b = open_book(&self.input, self.opt)?;
        Ok(self.book.get_or_init(|| b))
    }
}

impl Drop for CellsReader<'_> {
    /// drop closes the package.
    fn drop(&mut self) {
        if let Some(b) = self.book.get() {
            b.close();
        }
    }
}

/// read_cells is cells on the open Book.
pub(crate) fn read_cells(b: &Rc<Book>, req: &CellsRequest, opt: &Options) -> Result<CellsResult> {
    let limits = || b.err().map_err(over_limit);
    let t = b.resolve(&req.range, &req.sheet);
    limits()?;
    let t = t?;
    let Some(sh) = t.sheet else {
        return Err(bad_address(t.path, &gostd::errorf!("no sheet specified")));
    };
    let sheet_id = xlsx_model::sheet_id(&sh.name);
    let mut res = CellsResult {
        base: b.base.clone(),
        sheet: sheet_id.clone(),
        view: req.view.string(),
        hazards: b.hazards(),
        ..empty_result()
    };
    if sh.kind != SheetKind::Worksheet {
        b.notes.add(
            xlsx_model::NOTE_SHEET_KIND,
            &sheet_id,
            &format!("a {} has no cells to read", sheet_kind_word(sh.kind)),
        );
        res.notes = b.notes.list();
        return Ok(res);
    }
    let text = b.sheet_text(sh);
    limits()?;
    let text = text.map_err(|err| unreadable(t.path, &sh.name, Some(&err)))?;
    let text = text
        .text()
        .map_err(|err| unreadable(t.path, &sh.name, Some(&err)))?;
    let (mut r1, mut c1, mut r2, mut c2) = if t.whole {
        (1, 1, MAX_ROWS, MAX_COLS)
    } else {
        (t.r1, t.c1, t.r2, t.c2)
    };
    let rd = Rc::new(Reader {
        out: res.cells.clone(),
        group: req.group.then(Grouper::default),
        styler: req.styles.then(|| new_styler(b, &sh.name)),
        ..new_reader(
            new_converter(b, &sh.name),
            req.view,
            req.limit,
            opt.max_output(),
        )
    });
    let scan = xlsx_sheet::ScanOptions {
        from: r1,
        to: r2,
        col_from: c1,
        col_to: c2,
        row: Some({
            let rd = rd.clone();
            Rc::new(move |sr| rd.row(sr))
        }),
        problem: Some({
            let (notes, name) = (b.notes.clone(), sh.name.clone());
            Rc::new(move |p, row, col, _| note_problem(&notes, &name, p, row, col))
        }),
        skim_after_band: req.cells_only && !t.whole,
    };
    let ix = xlsx_sheet::scan(text, &scan);
    limits()?;
    let ix = ix.map_err(|err| {
        if !err.is(&err_row_too_large()) {
            return unreadable(t.path, &sh.name, Some(&err));
        }
        let first = rd.first_row();
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            t.path,
            "the cells of one row of the range pass the {} MiB output limit",
            opt.max_output() >> 20
        )
        .with_hint(format!(
            "read fewer columns, for example --range {}",
            xlsx_model::area(&sh.name, first, c1, first, c1)
        ))
        .into()
    })?;
    let used = ix.used_range();
    if let Some((r1, c1, r2, c2)) = used {
        res.used_range = xlsx_model::area(&sh.name, r1, c1, r2, c2);
    }
    if !t.whole {
        res.range = match t.kind {
            RangeKind::Rows => xlsx_model::rows(&sh.name, r1, r2),
            RangeKind::Cols => xlsx_model::cols(&sh.name, c1, c2),
            RangeKind::Cells => xlsx_model::area(&sh.name, r1, c1, r2, c2),
        };
    } else if let Some(used) = used {
        res.range = res.used_range.clone();
        (r1, c1, r2, c2) = used;
    }
    // The page: a whole sheet lists every merge, hyperlink, validation,
    // conditional format and hidden row and column run it holds, inside
    // its used range or not (R3: a merge of empty cells, a link on an
    // empty cell or a hidden empty row is still a unit a plan made); a
    // range lists those that meet it, hidden runs clipped to it.
    let mut page = SheetBox { r1, c1, r2, c2 };
    if t.whole {
        page = SheetBox {
            r1: 1,
            c1: 1,
            r2: MAX_ROWS,
            c2: MAX_COLS,
        };
    }
    let mut u = b.units(sh, text, &ix, page);
    // --limit and the output budget count the cells and the units that
    // begin in the rows read together (ruling B53); a cut read returns
    // the rows before the cut and the units that meet them.
    let marks = rd.marks.take();
    let starts = u.start_loads(page.r1, page.r2);
    let cut = cut_rows(
        &marks,
        &starts,
        req.limit,
        opt.max_output(),
        rd.cut_row.get(),
        rd.size_cut.get(),
    );
    // What the units still reach from the cut decides where next ends,
    // so it is taken before the lists are narrowed to the page.
    let reached = if cut.row > 0 { u.reach(cut.row) } else { None };
    let mut cells = 0;
    if cut.row > 0 {
        cells = take_back(&res.cells, &marks, cut.row);
        page.r2 = page.r2.min(cut.row - 1);
    }
    let (kept, total) = u.keep(page);
    (
        res.merges,
        res.hyperlinks,
        res.validations,
        res.conditional_formats,
    ) = (u.merges, u.hyperlinks, u.validations, u.cond_formats);
    if let Some(group) = &rd.group {
        res.groups = group.finish(&sh.name, &res.cells, req.view, cut.row);
    }
    let at = if res.range.is_empty() {
        sheet_id
    } else {
        res.range.clone()
    };
    let mut over = String::new();
    if cut.over_row > 0 {
        over = format!(
            "row {} holds {} entries, more than --limit {}, and is read whole",
            cut.over_row, cut.over_n, req.limit
        );
        if cut.row == 0 {
            b.notes.add(xlsx_model::NOTE_TRUNCATED, &at, &over);
        }
    }
    if cut.row > 0 {
        let (end, next) = rest_of(
            &t,
            &sh.name,
            cut.row,
            used,
            reached,
            SheetBox { r1, c1, r2, c2 },
        );
        let why = if cut.size_cut {
            format!("at the {} MiB output limit", opt.max_output() >> 20)
        } else {
            cli::AT_LIMIT.to_string()
        };
        let mut lists = listed_note(kept, total);
        if !lists.is_empty() {
            lists.insert_str(0, ": ");
        }
        if !over.is_empty() {
            over += "; ";
        }
        b.notes.add(
            xlsx_model::NOTE_TRUNCATED,
            &at,
            &format!("{over}read stopped at row {} of {end} after {cells} cells {why}{lists}; read {next} for the rest", cut.row),
        );
        res.truncated = Some(cli::Truncated::next(&next));
    }
    if let Some(styler) = &rd.styler {
        res.styles = Some(styler.finish(Some(&ix), c1, c2, cut.row));
    }
    res.hidden = hidden_lines(&sh.name, &ix, page);
    if req.styles {
        let (columns, rows) = line_sizes(&sh.name, &ix, page);
        (res.columns, res.rows) = (Some(columns), Some(rows));
    }
    res.auto_filter = b.auto_filter(sh, text, &ix, page.r1, page.c1, page.r2, page.c2);
    if req.cells_only {
        return Ok(CellsResult {
            base: res.base,
            sheet: res.sheet,
            view: res.view,
            cells: res.cells,
            groups: res.groups,
            truncated: res.truncated,
            styles: res.styles,
            columns: res.columns,
            rows: res.rows,
            hidden: res.hidden,
            ..empty_result()
        });
    }
    let placed = |c: &CommentEntry| {
        xlsx_model::parse_ref(&c.at).is_ok_and(|r| {
            let (row, col, ..) = r.range.bounds();
            (page.r1..=page.r2).contains(&row) && (page.c1..=page.c2).contains(&col)
        })
    };
    res.comments = b.sheet_comments(sh, &mut None, true);
    res.comments.retain(placed);
    limits()?;
    res.notes = b.notes.list();
    opt.mark("cells scanned");
    Ok(res)
}

/// hidden_lines are the hidden row and column runs of ix, the index of sheet
/// name, clipped to page.
pub(crate) fn hidden_lines(name: &str, ix: &xlsx_sheet::Index, page: SheetBox) -> Vec<String> {
    let rows = ix.hidden_rows(page.r1, page.r2).into_iter();
    let cols = ix.hidden_cols(page.c1, page.c2).into_iter();
    rows.map(|[from, to]| xlsx_model::rows(name, from, to))
        .chain(cols.map(|[from, to]| xlsx_model::cols(name, from, to)))
        .collect()
}

/// line_sizes are the columns and the rows of ix, the index of sheet name,
/// whose size is set by hand, clipped to page.
pub(crate) fn line_sizes(
    name: &str,
    ix: &xlsx_sheet::Index,
    page: SheetBox,
) -> (Vec<ColumnEntry>, Vec<RowEntry>) {
    let column = |run: xlsx_sheet::Sized| ColumnEntry {
        at: xlsx_model::cols(name, run.from, run.to),
        width: run.size,
    };
    let row = |run: xlsx_sheet::Sized| RowEntry {
        at: xlsx_model::rows(name, run.from, run.to),
        height: run.size,
    };
    let columns = ix.sized_cols(page.c1, page.c2).into_iter().map(column);
    let rows = ix.sized_rows(page.r1, page.r2).into_iter().map(row);
    (columns.collect(), rows.collect())
}

/// take_back removes from out the cells of the rows from cut_row, given the
/// marks of its rows, and returns how many entries the rows before count.
pub(crate) fn take_back(out: &CellMap, marks: &[RowMark], cut_row: i64) -> i32 {
    let k = marks.partition_point(|m| (m.row as i64) < cut_row);
    let m = k.checked_sub(1).map(|k| marks[k]).unwrap_or_default();
    out.truncate(m.buf as i64, m.cells as i64);
    m.count
}

/// rest_of is what a read of t on the sheet name, cut at cut_row, leaves: its
/// last row and its address. used is the sheet's used range, reached what
/// the units still reach (PageUnits::reach) and rect the cells read.
pub(crate) fn rest_of(
    t: &Target,
    name: &str,
    cut_row: i64,
    used: Option<(i64, i64, i64, i64)>,
    reached: Option<(i64, i64, i64)>,
    rect: SheetBox,
) -> (i64, String) {
    let mut end = used.map_or(0, |(_, _, r2, _)| r2);
    let (mut c1, mut c2) = (rect.c1, rect.c2);
    if let Some((last, left, right)) = reached {
        end = end.max(last);
        if t.whole {
            (c1, c2) = if used.is_some() {
                (c1.min(left), c2.max(right))
            } else {
                (left, right)
            };
        }
    }
    if !t.whole {
        end = end.min(rect.r2);
    }
    let next = if t.kind == RangeKind::Rows && !t.whole {
        xlsx_model::rows(name, cut_row, end)
    } else {
        xlsx_model::area(name, cut_row, c1, end, c2)
    };
    (end, next)
}

/// empty_result is a result with nothing in it.
fn empty_result() -> CellsResult {
    CellsResult {
        base: String::new(),
        sheet: String::new(),
        range: String::new(),
        used_range: String::new(),
        view: String::new(),
        cells: Rc::default(),
        groups: Vec::new(),
        merges: Vec::new(),
        hyperlinks: Vec::new(),
        comments: Vec::new(),
        validations: Vec::new(),
        conditional_formats: Vec::new(),
        auto_filter: None,
        hidden: Vec::new(),
        styles: None,
        columns: None,
        rows: None,
        truncated: None,
        hazards: Vec::new(),
        notes: Vec::new(),
    }
}

/// note_problem notes a problem of the scan of sheet name at row, col (0:
/// not known).
fn note_problem(notes: &xlsx_model::Notes, name: &str, p: xlsx_sheet::Problem, row: i64, col: i64) {
    let order = p == xlsx_sheet::PROBLEM_ORDER;
    let kind = if order {
        xlsx_model::NOTE_ORDER
    } else {
        xlsx_model::NOTE_GRID
    };
    if col > 0 {
        let reason = if order {
            "cell out of order or repeated"
        } else {
            "cell outside the grid or unreadable"
        };
        notes.add_cell(kind, name, row, col, reason);
    } else if row > 0 {
        let reason = if order {
            "row out of order or repeated"
        } else {
            "row outside the grid or unreadable"
        };
        notes.add_cell(kind, name, row, 1, reason);
    } else {
        notes.add(
            kind,
            &xlsx_model::sheet_id(name),
            "range or row outside the grid or unreadable",
        );
    }
}

/// reader is the state of one cell read's scan callback.
#[derive(Clone)]
pub(crate) struct Reader {
    pub(crate) conv: Rc<Converter>,
    pub(crate) view: View,
    pub(crate) limit: i64,
    pub(crate) out: Rc<CellMap>,
    /// pending holds one row's Shown entries while the limit is checked.
    pub(crate) pending: RefCell<Vec<PendingCell>>,
    /// cutRow is the first row not read (0 while not cut).
    pub(crate) cut_row: Cell<i64>,
    pub(crate) count: Cell<i64>,
    pub(crate) group: Option<Grouper>,
    pub(crate) styler: Option<Styler>,
    /// bytes estimates the encoded size of what was added; maxBytes is
    /// Options.maxOutput. sizeCut says the cut came from it, not --limit.
    pub(crate) bytes: Cell<i64>,
    pub(crate) max_bytes: i64,
    pub(crate) size_cut: Cell<bool>,
    /// marks are, per row added, the totals after it, so that a cut the
    /// unit lists move earlier (cutRows) can take the rows back.
    pub(crate) marks: RefCell<Vec<RowMark>>,
}

/// rowMark is the state of a read after one row was added: the row, the
/// entries counted, the bytes of the cell buffer, the cells in it and the
/// estimated output bytes, all running totals. int32 keeps it at 20
/// bytes a row: every total is bounded by the output budget.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RowMark {
    pub(crate) row: i32,
    pub(crate) count: i32,
    pub(crate) buf: i32,
    pub(crate) cells: i32,
    pub(crate) bytes: i32,
}

/// new_reader returns the state of a read of at most limit entries and
/// max_bytes of output in view, with neither groups nor styles.
pub(crate) fn new_reader(conv: Rc<Converter>, view: View, limit: i64, max_bytes: i64) -> Reader {
    Reader {
        conv,
        view,
        limit,
        out: Rc::default(),
        pending: RefCell::default(),
        cut_row: Cell::default(),
        count: Cell::default(),
        group: None,
        styler: None,
        bytes: Cell::default(),
        max_bytes,
        size_cut: Cell::default(),
        marks: RefCell::default(),
    }
}

gostd::sentinel! {
    /// errRowTooLarge stops a read whose first row alone passes the output
    /// budget.
    pub(crate) fn err_row_too_large = "read: one row's cells exceed the output budget"
}

/// entrySize is an upper estimate of an entry's encoded size: its texts,
/// escaped at worst six bytes a byte for control characters but in
/// practice near their length, plus the keys and punctuation.
pub(crate) fn entry_size(e: &Entry) -> i64 {
    (e.value.text.len() + e.formula.len() + e.spill.len() + 48) as i64
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PendingCell {
    pub(crate) row: i64,
    pub(crate) col: i64,
    pub(crate) e: Entry,
    pub(crate) master: i64,
    pub(crate) shared: bool,
}

impl Reader {
    /// row is the sheet.ScanOptions.Row callback: convert the row, apply the
    /// limit, add it. It returns sheet.ErrStopRows when the limit cuts.
    pub(crate) fn row(&self, sr: &xlsx_sheet::Row) -> Result<()> {
        self.conv.ix.replace(sr.index.clone());
        self.cells(sr.num, &sr.cells)?;
        if let Some(styler) = &self.styler {
            styler.row(sr);
        }
        Ok(())
    }

    /// cells is row for the cells of row num, once conv has its index and
    /// but for the styles.
    pub(crate) fn cells(&self, num: i64, cells: &[xlsx_sheet::RawCell]) -> Result<()> {
        let mut pending = self.pending.take();
        pending.clear();
        let res = self.add_row(num, cells, &mut pending);
        self.pending.replace(pending);
        res
    }

    /// add_row is cells with the emptied pending list, which it leaves filled
    /// when the row is not added.
    fn add_row(
        &self,
        num: i64,
        cells: &[xlsx_sheet::RawCell],
        pending: &mut Vec<PendingCell>,
    ) -> Result<()> {
        let mut row_bytes = 0;
        for rc in cells {
            let Some(e) = self
                .conv
                .entry_in(rc, self.view)
                .filter(|e| e.shown(self.view))
            else {
                continue;
            };
            row_bytes += entry_size(&e);
            let shared = rc.f.present
                && rc.f.type_ == xlsx_sheet::FormulaType::Shared
                && rc.f.siok
                && !e.formula.is_empty();
            pending.push(PendingCell {
                row: rc.row,
                col: rc.col,
                e,
                master: rc.master,
                shared,
            });
            if self.bytes.get() + row_bytes > self.max_bytes {
                // Stop holding more of this row: it cannot be added.
                if self.count.get() == 0 {
                    return Err(err_row_too_large());
                }
                self.cut_row.set(num);
                self.size_cut.set(true);
                return Err(xlsx_sheet::err_stop_rows());
            }
        }
        let count = self.count.get() + pending.len() as i64;
        if self.limit > 0 && self.count.get() > 0 && count > self.limit {
            self.cut_row.set(num);
            return Err(xlsx_sheet::err_stop_rows());
        }
        self.bytes.set(self.bytes.get() + row_bytes);
        for c in pending.drain(..) {
            match &self.group {
                Some(group) if c.shared => {
                    let ix = self.conv.ix.borrow();
                    let of = ix.as_ref().map_or(0, |ix| group.of(ix, c.master));
                    group.add(of, c);
                }
                _ => self.out.add(c.row, c.col, &c.e, self.view),
            }
        }
        self.count.set(count);
        // Rows are at most 1,048,576 and the totals are bounded by the output
        // budget.
        let mark = RowMark {
            row: num as i32,
            count: count as i32,
            buf: self.out.buf_len() as i32,
            cells: self.out.len() as i32,
            bytes: self.bytes.get() as i32,
        };
        self.marks.borrow_mut().push(mark);
        Ok(())
    }
}

/// grouper collects the shared-formula cells of a --group read (chunk 6).
/// Cells keeps writing every other cell to CellMap as it reads; a shared
/// cell (F.Type sheet.Shared, master or child, with a derivable formula)
/// goes to add instead, keyed by its group (of). Cell order in CellMap is then no
/// longer strictly row-major (ungrouped shared cells are written after
/// the scan, in row-major order among themselves); --group's output says
/// so in help (approved).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Grouper {
    /// cells holds the cells of each group; last is the master of each si
    /// read last, with its group.
    pub(crate) cells: RefCell<BTreeMap<i64, Vec<PendingCell>>>,
    pub(crate) last: RefCell<std::collections::HashMap<i64, MasterGroup>>,
}

impl Grouper {
    /// add records a shared-formula cell of a group.
    pub(crate) fn add(&self, group: i64, c: PendingCell) {
        self.cells.borrow_mut().entry(group).or_default().push(c);
    }

    /// finish returns the groups, in the order of their top-left cells
    /// (row-major), and writes the cells of groups that do not qualify to out
    /// in row-major order, leaving out members in row cut or later (cut 0:
    /// none; a read the unit lists cut earlier than the scan). A group qualifies when it has two or more members
    /// in the range and they fill their bounding rectangle exactly; At is
    /// that rectangle (model.Area) and F the top-left member's formula.
    pub(crate) fn finish(&self, sheet: &str, out: &CellMap, view: View, cut: i64) -> Vec<Group> {
        let mut groups: Vec<((i64, i64), Group)> = Vec::new();
        let mut loose: Vec<PendingCell> = Vec::new();
        for mut members in self.cells.take().into_values() {
            if cut > 0 {
                members.retain(|c| c.row < cut);
            }
            let Some(mut top) = members.first() else {
                continue;
            };
            let (mut r1, mut c1, mut r2, mut c2) = (top.row, top.col, top.row, top.col);
            for m in &members {
                if (m.row, m.col) < (top.row, top.col) {
                    top = m;
                }
                (r1, c1) = (r1.min(m.row), c1.min(m.col));
                (r2, c2) = (r2.max(m.row), c2.max(m.col));
            }
            if members.len() >= 2 && members.len() as i64 == (r2 - r1 + 1) * (c2 - c1 + 1) {
                groups.push((
                    (r1, c1),
                    Group {
                        at: xlsx_model::area(sheet, r1, c1, r2, c2),
                        f: top.e.formula.clone(),
                    },
                ));
            } else {
                loose.append(&mut members);
            }
        }
        groups.sort_by_key(|&(top, _)| top);
        loose.sort_by_key(|c| (c.row, c.col));
        for c in loose {
            out.add(c.row, c.col, &c.e, view);
        }
        groups.into_iter().map(|(_, group)| group).collect()
    }
}

impl Reader {
    /// firstRow is the row of the pending cells (the row that was too large).
    pub(crate) fn first_row(&self) -> i64 {
        self.pending.borrow().first().map_or(1, |c| c.row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// member is the shared formula cell at row, col.
    fn member(row: i64, col: i64) -> PendingCell {
        let e = Entry {
            formula: format!("=R{row}C{col}"),
            ..Entry::default()
        };
        PendingCell {
            row,
            col,
            e,
            master: 0,
            shared: true,
        }
    }

    #[test]
    fn groups_fill_a_rectangle() {
        let g = Grouper::default();
        for r in 1..=5 {
            g.add(0, member(r, 2));
        }
        // C2 and C4 do not fill C2:C4; a lone member is no group.
        g.add(1, member(4, 3));
        g.add(1, member(2, 3));
        g.add(2, member(9, 1));
        let out = CellMap::default();
        let groups = g.finish("G", &out, xlsx_model::VIEW_FORMULAS, 5);
        assert_eq!(
            groups,
            [Group {
                at: "G!B1:B4".into(),
                f: "=R1C2".into()
            }]
        );
        assert_eq!(
            out.marshal_json().unwrap(),
            br#"{"C2":"=R2C3","C4":"=R4C3"}"#
        );
    }

    /// --group lists the cells of two masters with one si as two groups, each
    /// with its own formula, and as one where the second holds the formula of
    /// the first.
    #[test]
    fn group_by_master() {
        use crate::fixtures_test::{Fx, FxSheet};
        let rows = concat!(
            r#"<row r="1"><c r="A1"><f t="shared" ref="A1:A2" si="0">C1*2</f></c></row>"#,
            r#"<row r="2"><c r="A2"><f t="shared" si="0"/></c></row>"#,
            r#"<row r="3"><c r="A3"><f t="shared" ref="A3:A4" si="0">D9+5</f></c></row>"#,
            r#"<row r="4"><c r="A4"><f t="shared" si="0"/></c></row>"#,
            r#"<row r="5"><c r="A5"><f t="shared" si="0">D11+5</f></c></row>"#
        );
        let f = Fx {
            sheets: vec![FxSheet {
                name: "G",
                rows: rows.into(),
                ..FxSheet::default()
            }],
            ..Fx::default()
        };
        let req = CellsRequest {
            sheet: "sheet:G".into(),
            view: xlsx_model::VIEW_FORMULAS,
            group: true,
            ..CellsRequest::default()
        };
        let res = cells(&f.zip(), &req, &Options::default()).unwrap();
        let want = [("G!A1:A2", "=C1*2"), ("G!A3:A5", "=D9+5")].map(|(at, f)| Group {
            at: at.into(),
            f: f.into(),
        });
        assert_eq!(res.groups, want);
    }
}
