use crate::resolve::Target;
use crate::*;
use gostd::Result;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use xlsx_formula::{MAX_COLS, MAX_ROWS, RangeKind};
use xlsx_model::Shows;
use xlsx_sheet::SheetBox;

/// RangeRead is what CellsReader::ranges reads of a range: the fields of
/// CellsResult that apply compares or shows, each empty unless asked for.
#[derive(Clone, Default)]
pub struct RangeRead {
    pub cells: Rc<CellMap>,
    pub truncated: Option<cli::Truncated>,
    pub merges: Vec<String>,
    pub hyperlinks: Vec<HyperlinkEntry>,
    pub validations: Vec<ValidationEntry>,
    pub conditional_formats: Vec<CondFormatEntry>,
    pub auto_filter: Option<AutoFilterEntry>,
    pub styles: Vec<StyleRegion>,
    pub columns: Vec<ColumnEntry>,
    pub rows: Vec<RowEntry>,
    pub hidden: Vec<String>,
}

/// RangeRequest is one range to read and what to read of it. Without a fact
/// stored after the sheet's rows (Shows::after_rows) the package must be one
/// scanned in full before (CellsRequest.cells_only).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct RangeRequest<'a> {
    pub at: &'a str,
    pub shows: Shows,
}

/// Band is one range of a sheet being read: its place in the request, its
/// target and the state of its read.
struct Band<'a> {
    at: usize,
    shows: Shows,
    t: Target<'a>,
    rd: Reader,
    /// done says the read takes no more rows; failed that it has an error.
    done: Cell<bool>,
    failed: Cell<bool>,
    /// read holds what comes from the sheet's index.
    read: RangeRead,
}

impl RangeRead {
    /// of is what shows asks for of the read c.
    fn of(c: CellsResult, shows: Shows) -> RangeRead {
        /// asked is v when it is asked for.
        fn asked<T: Default>(yes: bool, v: T) -> T {
            if yes { v } else { T::default() }
        }
        let sizes = shows.has(Shows::SIZES);
        RangeRead {
            cells: asked(shows.has(Shows::CELLS), c.cells),
            truncated: asked(shows.has(Shows::CELLS), c.truncated),
            merges: asked(shows.has(Shows::MERGES), c.merges),
            hyperlinks: asked(shows.has(Shows::HYPERLINKS), c.hyperlinks),
            validations: asked(shows.has(Shows::VALIDATIONS), c.validations),
            conditional_formats: asked(
                shows.has(Shows::CONDITIONAL_FORMATS),
                c.conditional_formats,
            ),
            auto_filter: asked(shows.has(Shows::AUTO_FILTER), c.auto_filter),
            styles: asked(shows.has(Shows::STYLES), c.styles.unwrap_or_default()),
            columns: asked(sizes, c.columns.unwrap_or_default()),
            rows: asked(sizes, c.rows.unwrap_or_default()),
            hidden: asked(sizes, c.hidden),
        }
    }
}

impl CellsReader<'_> {
    /// ranges gives each, for every range asked for by its place, what cells
    /// with limit returns for it: the same cells, cut and error, each range
    /// counting its own limit and output budget. The ranges of one sheet are read in
    /// one scan of it, up to the last row of them all, so the cost is that
    /// of the sheet and of the cells returned, not of a scan a range. The
    /// ranges come sheet by sheet, not in the order asked for. A range without
    /// Shows::CELLS has no cells read; a run of columns or rows is one.
    pub fn ranges(
        &self,
        asked: &[RangeRequest],
        limit: i64,
        mut each: impl FnMut(usize, Result<RangeRead>) -> Result<()>,
    ) -> Result<()> {
        let alone = |i: usize| {
            let RangeRequest { at, shows } = asked[i];
            let one = CellsRequest {
                range: at.into(),
                limit: if shows.has(Shows::CELLS) { limit } else { 1 },
                cells_only: !shows.after_rows(),
                styles: shows.has(Shows::STYLES.or(Shows::SIZES)),
                ..CellsRequest::default()
            };
            self.cells(&one).map(|c| RangeRead::of(c, shows))
        };
        let mut single = Vec::new();
        let mut sheets: Vec<Vec<(usize, Shows, Target)>> = Vec::new();
        match self.open() {
            Err(_) => single.extend(0..asked.len()),
            Ok(b) => {
                let mut places: HashMap<*const SheetInfo, usize> = HashMap::new();
                for (i, one) in asked.iter().enumerate() {
                    match b.resolve(one.at, "") {
                        Ok(t)
                            if !t.whole
                                && t.sheet.is_some_and(|sh| sh.kind == SheetKind::Worksheet) =>
                        {
                            let key = t.sheet.map_or(std::ptr::null(), std::ptr::from_ref);
                            let place = *places.entry(key).or_insert(sheets.len());
                            if place == sheets.len() {
                                sheets.push(Vec::new());
                            }
                            sheets[place].push((i, one.shows, t));
                        }
                        _ => single.push(i),
                    }
                }
            }
        }
        for targets in sheets {
            if let [(i, shows, _)] = targets[..]
                && shows.has(Shows::CELLS)
            {
                each(i, alone(i))?;
                continue;
            }
            // What the scan of them all cannot read is read range by range.
            let places: Vec<usize> = targets.iter().map(|&(i, ..)| i).collect();
            match self.read_bands(targets, limit) {
                Some((bands, page)) => {
                    for band in bands {
                        let at = band.at;
                        let read = if band.failed.get() {
                            alone(at)
                        } else {
                            Ok(page.finish(band, limit, self.opt))
                        };
                        each(at, read)?;
                    }
                }
                None => {
                    for i in places {
                        each(i, alone(i))?;
                    }
                }
            }
        }
        for i in single {
            each(i, alone(i))?;
        }
        Ok(())
    }

    /// read_bands scans the sheet of targets (all on one, in any order) once
    /// for the cells of each, and builds the sheet's units; None when the
    /// scan fails or the package passes a limit.
    fn read_bands<'b>(
        &'b self,
        targets: Vec<(usize, Shows, Target<'b>)>,
        limit: i64,
    ) -> Option<(Vec<Band<'b>>, SheetUnits)> {
        let b = self.open().ok()?;
        let sh = targets.first()?.2.sheet?;
        let text = b.sheet_text(sh);
        b.err().ok()?;
        let text = text.ok()?;
        let text = text.text().ok()?;
        let conv = new_converter(b, &sh.name);
        let mut bands: Vec<Band> = targets
            .into_iter()
            .map(|(at, shows, mut t)| {
                let rd = Reader {
                    styler: shows.has(Shows::STYLES).then(|| new_styler(b, &sh.name)),
                    ..new_reader(
                        conv.clone(),
                        xlsx_model::View::default(),
                        limit,
                        self.opt.max_output(),
                    )
                };
                // What is asked of columns alone is stored before the rows.
                if t.kind == RangeKind::Cols && !shows.has(Shows::CELLS.or(Shows::STYLES)) {
                    t.r2 = t.r1;
                }
                Band {
                    at,
                    shows,
                    t,
                    rd,
                    done: Cell::default(),
                    failed: Cell::default(),
                    read: RangeRead::default(),
                }
            })
            .collect();
        bands.sort_by_key(|band| band.t.r1);
        // The ranges whose rows hold the current one, and the first that
        // starts below it.
        let active: RefCell<Vec<usize>> = RefCell::default();
        let below = Cell::new(0);
        let row = |sr: &xlsx_sheet::Row| -> Result<()> {
            let mut active = active.borrow_mut();
            while let Some(band) = bands.get(below.get())
                && band.t.r1 <= sr.num
            {
                active.push(below.get());
                below.set(below.get() + 1);
            }
            conv.ix.replace(sr.index.clone());
            active.retain(|&k| {
                let Band {
                    t,
                    shows,
                    rd,
                    done,
                    failed,
                    ..
                } = &bands[k];
                if t.r2 < sr.num {
                    return false;
                }
                let from = sr.cells.partition_point(|c| c.col < t.c1);
                let to = from + sr.cells[from..].partition_point(|c| c.col <= t.c2);
                if from == to || !shows.has(Shows::CELLS) {
                    return true;
                }
                if let Err(err) = rd.cells(sr.num, &sr.cells[from..to]) {
                    done.set(true);
                    failed.set(!err.is(&xlsx_sheet::err_stop_rows()));
                } else if let Some(styler) = &rd.styler {
                    styler.cells(sr, &sr.cells[from..to]);
                }
                !done.get()
            });
            if active.is_empty() && below.get() == bands.len() {
                return Err(xlsx_sheet::err_stop_rows());
            }
            Ok(())
        };
        let hull = |f: fn(&Target) -> i64| bands.iter().map(move |band| f(&band.t));
        let scan = xlsx_sheet::ScanOptions {
            from: hull(|t| t.r1).min()?,
            to: hull(|t| t.r2).max()?,
            col_from: hull(|t| t.c1).min()?,
            col_to: hull(|t| t.c2).max()?,
            row: Some(Rc::new(row)),
            problem: None,
            skim_after_band: !bands.iter().any(|band| band.shows.after_rows()),
        };
        let ix = xlsx_sheet::scan(text, &scan);
        drop(scan);
        b.err().ok()?;
        let ix = ix.ok()?;
        let units = b.units(
            sh,
            text,
            &ix,
            SheetBox {
                r1: 1,
                c1: 1,
                r2: MAX_ROWS,
                c2: MAX_COLS,
            },
        );
        for Band { t, shows, read, .. } in &mut bands {
            if shows.has(Shows::AUTO_FILTER) {
                read.auto_filter = b.auto_filter(sh, text, &ix, t.r1, t.c1, t.r2, t.c2);
            }
            if shows.has(Shows::SIZES) {
                // A run of columns says nothing of rows, nor one of rows of
                // columns: 0..0 holds no line.
                let none = SheetBox::default();
                let page = match t.kind {
                    RangeKind::Cols => SheetBox {
                        c1: t.c1,
                        c2: t.c2,
                        ..none
                    },
                    RangeKind::Rows => SheetBox {
                        r1: t.r1,
                        r2: t.r2,
                        ..none
                    },
                    RangeKind::Cells => SheetBox {
                        r1: t.r1,
                        c1: t.c1,
                        r2: t.r2,
                        c2: t.c2,
                    },
                };
                (read.columns, read.rows) = line_sizes(&sh.name, &ix, page);
                read.hidden = hidden_lines(&sh.name, &ix, page);
            }
        }
        b.err().ok()?;
        Some((bands, SheetUnits::new(&sh.name, ix.used_range(), units)))
    }
}

/// SheetUnits are the units of a whole sheet, indexed by the rows they span.
struct SheetUnits {
    name: String,
    used: Option<(i64, i64, i64, i64)>,
    /// geo is each unit's geometry, by first row, with its list and its place
    /// there.
    geo: Vec<(UnitGeo, (usize, usize))>,
    /// last[i] is the last row that geo[..=i] reach.
    last: Vec<i64>,
    units: PageUnits,
}

impl SheetUnits {
    /// new indexes the units u of the sheet name, whose used range is used.
    fn new(name: &str, used: Option<(i64, i64, i64, i64)>, mut u: PageUnits) -> SheetUnits {
        let mut geo = Vec::with_capacity(u.geo.iter().map(Vec::len).sum());
        for (list, units) in std::mem::take(&mut u.geo).into_iter().enumerate() {
            geo.extend(units.into_iter().enumerate().map(|(i, g)| (g, (list, i))));
        }
        geo.sort_by_key(|(g, _)| g.first);
        let reach = geo.iter().scan(0, |last, (g, _)| {
            *last = g.last.max(*last);
            Some(*last)
        });
        let last = reach.collect();
        SheetUnits {
            name: name.into(),
            used,
            geo,
            last,
            units: u,
        }
    }

    /// meeting yields the units with a cell in rect.
    fn meeting(&self, rect: SheetBox) -> impl Iterator<Item = &(UnitGeo, (usize, usize))> {
        let from = self.last.partition_point(|&last| last < rect.r1);
        let to = self.geo.partition_point(|(g, _)| g.first <= rect.r2);
        self.geo[from.min(to)..to]
            .iter()
            .filter(move |(g, _)| g.meets(rect))
    }

    /// finish is the read of band once its sheet is scanned: read_cells after
    /// its scan, for a range.
    fn finish(&self, band: Band, limit: i64, opt: &Options) -> RangeRead {
        let Band {
            t, rd, shows, read, ..
        } = band;
        if !shows.has(Shows::CELLS) && !shows.after_rows() {
            return read;
        }
        let mut rect = SheetBox {
            r1: t.r1,
            c1: t.c1,
            r2: t.r2,
            c2: t.c2,
        };
        let marks = rd.marks.take();
        // The units that begin in the range's rows.
        let from = self.geo.partition_point(|(g, _)| g.first < rect.r1);
        let to = self.geo.partition_point(|(g, _)| g.first <= rect.r2);
        let starts = row_loads(
            self.geo[from..to]
                .iter()
                .map(|(g, _)| g)
                .filter(|g| g.meets(rect)),
        );
        let cut = cut_rows(
            &marks,
            &starts,
            limit,
            opt.max_output(),
            rd.cut_row.get(),
            rd.size_cut.get(),
        );
        let mut truncated = None;
        if cut.row > 0 {
            let reached = reach_of(self.meeting(rect).map(|(g, _)| g), cut.row);
            take_back(&rd.out, &marks, cut.row);
            truncated = Some(cli::Truncated::next(
                &rest_of(&t, &self.name, cut.row, self.used, reached, rect).1,
            ));
            rect.r2 = rect.r2.min(cut.row - 1);
        }
        let mut met: [Vec<usize>; N_LISTS] = Default::default();
        if shows.after_rows() {
            for &(_, (list, i)) in self.meeting(rect) {
                met[list].push(i);
            }
        }
        met.iter_mut().for_each(|places| places.sort_unstable());
        /// kept are the entries of list at places when they are asked for.
        fn kept<T: Clone>(asked: bool, list: &[T], places: &[usize]) -> Vec<T> {
            let places = if asked { places } else { &[] };
            places.iter().map(|&i| list[i].clone()).collect()
        }
        let u = &self.units;
        RangeRead {
            merges: kept(shows.has(Shows::MERGES), &u.merges, &met[LIST_MERGES]),
            hyperlinks: kept(
                shows.has(Shows::HYPERLINKS),
                &u.hyperlinks,
                &met[LIST_HYPERLINKS],
            ),
            validations: kept(
                shows.has(Shows::VALIDATIONS),
                &u.validations,
                &met[LIST_VALIDATIONS],
            ),
            conditional_formats: kept(
                shows.has(Shows::CONDITIONAL_FORMATS),
                &u.cond_formats,
                &met[LIST_COND_FORMATS],
            ),
            styles: rd
                .styler
                .as_ref()
                .map(|styler| styler.finish(None, t.c1, t.c2, cut.row))
                .unwrap_or_default(),
            cells: rd.out,
            truncated,
            ..read
        }
    }
}
