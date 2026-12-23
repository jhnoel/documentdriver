use crate::resolve::Target;
use crate::*;
use gostd::Result;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use xlsx_formula::{MAX_COLS, MAX_ROWS};
use xlsx_sheet::SheetBox;

/// RangeRead is what CellsReader::ranges reads of a range: the fields of
/// CellsResult that apply compares or shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangeRead {
    pub cells: Rc<CellMap>,
    pub truncated: Option<cli::Truncated>,
    /// hyperlinks is empty unless asked for.
    pub hyperlinks: Vec<HyperlinkEntry>,
}

/// RangesRequest is what a read of several ranges shows of each.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct RangesRequest {
    /// limit is CellsRequest.limit, of each range on its own.
    pub limit: i64,
    /// hyperlinks asks for the ranges' hyperlinks. Without it the package
    /// must be one scanned in full before (CellsRequest.cells_only).
    pub hyperlinks: bool,
}

/// Band is one range of a sheet being read: its place in the request, its
/// target and the state of its read.
struct Band<'a> {
    at: usize,
    t: Target<'a>,
    rd: Reader,
    /// done says the read takes no more rows; failed that it has an error.
    done: Cell<bool>,
    failed: Cell<bool>,
}

impl CellsReader<'_> {
    /// ranges gives each, for every address of ids by its place, what cells
    /// returns for it: the same cells, cut and error, each range counting
    /// its own limit and output budget. The ranges of one sheet are read in
    /// one scan of it, up to the last row of them all, so the cost is that
    /// of the sheet and of the cells returned, not of a scan a range. The
    /// ranges come sheet by sheet, not in the order of ids.
    pub fn ranges(
        &self,
        ids: &[&str],
        req: RangesRequest,
        mut each: impl FnMut(usize, Result<RangeRead>) -> Result<()>,
    ) -> Result<()> {
        let alone = |i: usize| {
            let one = CellsRequest {
                range: ids[i].into(),
                limit: req.limit,
                cells_only: !req.hyperlinks,
                ..CellsRequest::default()
            };
            self.cells(&one).map(|c| RangeRead {
                cells: c.cells,
                truncated: c.truncated,
                hyperlinks: c.hyperlinks,
            })
        };
        let mut single = Vec::new();
        let mut sheets: Vec<Vec<(usize, Target)>> = Vec::new();
        match self.open() {
            Err(_) => single.extend(0..ids.len()),
            Ok(b) => {
                let mut places: HashMap<*const SheetInfo, usize> = HashMap::new();
                for (i, id) in ids.iter().enumerate() {
                    match b.resolve(id, "") {
                        Ok(t)
                            if !t.whole
                                && t.sheet.is_some_and(|sh| sh.kind == SheetKind::Worksheet) =>
                        {
                            let key = t.sheet.map_or(std::ptr::null(), std::ptr::from_ref);
                            let place = *places.entry(key).or_insert(sheets.len());
                            if place == sheets.len() {
                                sheets.push(Vec::new());
                            }
                            sheets[place].push((i, t));
                        }
                        _ => single.push(i),
                    }
                }
            }
        }
        for targets in sheets {
            if let [(i, _)] = targets[..] {
                each(i, alone(i))?;
                continue;
            }
            // What the scan of them all cannot read is read range by range.
            let places: Vec<usize> = targets.iter().map(|&(i, _)| i).collect();
            match self.read_bands(targets, req) {
                Some((bands, page)) => {
                    for band in bands {
                        let at = band.at;
                        let read = if band.failed.get() {
                            alone(at)
                        } else {
                            Ok(page.finish(band, req, self.opt))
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
        targets: Vec<(usize, Target<'b>)>,
        req: RangesRequest,
    ) -> Option<(Vec<Band<'b>>, SheetUnits)> {
        let b = self.open().ok()?;
        let sh = targets.first()?.1.sheet?;
        let text = b.sheet_text(sh);
        b.err().ok()?;
        let text = text.ok()?;
        let text = text.text().ok()?;
        let conv = new_converter(b, &sh.name);
        let mut bands: Vec<Band> = targets
            .into_iter()
            .map(|(at, t)| {
                let rd = new_reader(
                    conv.clone(),
                    xlsx_model::View::default(),
                    req.limit,
                    self.opt.max_output(),
                );
                Band {
                    at,
                    t,
                    rd,
                    done: Cell::default(),
                    failed: Cell::default(),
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
                if from == to {
                    return true;
                }
                if let Err(err) = rd.cells(sr.num, &sr.cells[from..to]) {
                    done.set(true);
                    failed.set(!err.is(&xlsx_sheet::err_stop_rows()));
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
            skim_after_band: !req.hyperlinks,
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
        b.err().ok()?;
        Some((bands, SheetUnits::new(&sh.name, ix.used_range(), units)))
    }
}

/// SheetUnits are the units of a whole sheet, indexed by the rows they span.
struct SheetUnits {
    name: String,
    used: Option<(i64, i64, i64, i64)>,
    /// geo is each unit's geometry, by first row; those of hyperlinks come
    /// with their place in links.
    geo: Vec<(UnitGeo, Option<usize>)>,
    /// last[i] is the last row that geo[..=i] reach.
    last: Vec<i64>,
    links: Vec<HyperlinkEntry>,
}

impl SheetUnits {
    /// new indexes the units u of the sheet name, whose used range is used.
    fn new(name: &str, used: Option<(i64, i64, i64, i64)>, u: PageUnits) -> SheetUnits {
        let mut geo = Vec::with_capacity(u.geo.iter().map(Vec::len).sum());
        for (list, units) in u.geo.into_iter().enumerate() {
            geo.extend(
                units
                    .into_iter()
                    .enumerate()
                    .map(|(i, g)| (g, (list == LIST_HYPERLINKS).then_some(i))),
            );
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
            links: u.hyperlinks,
        }
    }

    /// meeting yields the units with a cell in rect.
    fn meeting(&self, rect: SheetBox) -> impl Iterator<Item = &(UnitGeo, Option<usize>)> {
        let from = self.last.partition_point(|&last| last < rect.r1);
        let to = self.geo.partition_point(|(g, _)| g.first <= rect.r2);
        self.geo[from.min(to)..to]
            .iter()
            .filter(move |(g, _)| g.meets(rect))
    }

    /// finish is the read of band once its sheet is scanned: read_cells after
    /// its scan, for a range.
    fn finish(&self, band: Band, req: RangesRequest, opt: &Options) -> RangeRead {
        let Band { t, rd, .. } = band;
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
            req.limit,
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
        let mut links: Vec<usize> = Vec::new();
        if req.hyperlinks {
            links = self.meeting(rect).filter_map(|&(_, link)| link).collect();
            links.sort_unstable();
        }
        RangeRead {
            cells: rd.out,
            truncated,
            hyperlinks: links.into_iter().map(|i| self.links[i].clone()).collect(),
        }
    }
}
