use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// StyleRegion is one entry of read --detail styles: a rectangle of
/// stored cells that share one format, and that format in range.format's
/// fields (a plan that sends it back as range.format changes nothing).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct StyleRegion {
    #[tag(json = "at")]
    pub at: String,
    #[tag(embed)]
    pub format: xlsx_cellfmt::Format,
}

/// styler builds the style regions of a read, one row at a time: each
/// row's stored cells with a format other than the default become runs
/// of adjacent cells with the same format, and a run extends the
/// rectangle above it when that rectangle spans the same columns with
/// the same format and ended on the row before. Memory is the open
/// rectangles of one row plus the regions found.
#[derive(Clone)]
pub(crate) struct Styler {
    pub(crate) b: Rc<Book>,
    pub(crate) styles: Option<Rc<Styles>>,
    pub(crate) sheet: String,
    pub(crate) open: RefCell<Vec<Rect>>,
    pub(crate) done: RefCell<Vec<Rect>>,
    pub(crate) runs: RefCell<Vec<Rect>>,
    /// rowStyled says a read row has a format of its own.
    pub(crate) row_styled: Cell<bool>,
}

/// rect is a rectangle of cells r1..r2 by c1..c2 with one format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Rect {
    pub(crate) r1: i64,
    pub(crate) c1: i64,
    pub(crate) r2: i64,
    pub(crate) c2: i64,
    pub(crate) f: Rc<CellFormat>,
}

/// newStyler returns the styler of a read of sheet name.
pub(crate) fn new_styler(b: &Rc<Book>, name: &str) -> Styler {
    Styler {
        b: b.clone(),
        styles: b.styles(),
        sheet: name.to_string(),
        open: RefCell::default(),
        done: RefCell::default(),
        runs: RefCell::default(),
        row_styled: Cell::default(),
    }
}

impl Styler {
    /// row adds a scanned row's stored cells.
    pub(crate) fn row(&self, sr: &xlsx_sheet::Row) {
        self.cells(sr, &sr.cells);
    }

    /// cells is row for cells, some of the row's.
    pub(crate) fn cells(&self, sr: &xlsx_sheet::Row, cells: &[xlsx_sheet::RawCell]) {
        if sr.styled {
            self.row_styled.set(true);
        }
        let mut runs = self.runs.take();
        runs.clear();
        for rc in cells {
            let note = |why: &str| {
                self.b
                    .notes
                    .add_cell(xlsx_model::NOTE_STYLE, &self.sheet, rc.row, rc.col, why)
            };
            if !rc.sok {
                note("a style index that does not parse is not shown");
                continue;
            }
            let Some(styles) = &self.styles else { continue };
            let f = styles.format(rc.s);
            for why in &f.reasons {
                note(why);
            }
            if f.key.is_empty() {
                continue;
            }
            match runs.last_mut() {
                Some(run) if run.c2 == rc.col - 1 && run.f.key == f.key => run.c2 = rc.col,
                _ => runs.push(Rect {
                    r1: rc.row,
                    c1: rc.col,
                    r2: rc.row,
                    c2: rc.col,
                    f,
                }),
            }
        }
        // Merge the runs (ascending c1) with the open rectangles (ascending
        // c1): a match extends, an unmatched rectangle closes.
        let mut next = Vec::with_capacity(runs.len());
        let mut open = self.open.take().into_iter().peekable();
        let mut done = self.done.take();
        for run in runs.drain(..) {
            while let Some(o) = open.next_if(|o| o.c1 < run.c1) {
                done.push(o);
            }
            let above = |o: &Rect| {
                o.c1 == run.c1 && o.c2 == run.c2 && o.f.key == run.f.key && o.r2 == sr.num - 1
            };
            next.push(match open.next_if(above) {
                Some(o) => Rect { r2: sr.num, ..o },
                None => run,
            });
        }
        done.extend(open);
        self.done.replace(done);
        self.open.replace(next);
        self.runs.replace(runs);
    }

    /// finish returns the regions in the order of their top-left cells,
    /// clipped to the rows before cut (cut 0: none; a read the unit lists cut
    /// earlier than the scan), and notes row and column formats the regions
    /// cannot show: Excel gives them to the cells the file does not store.
    pub(crate) fn finish(
        &self,
        ix: Option<&xlsx_sheet::Index>,
        c1: i64,
        c2: i64,
        cut: i64,
    ) -> Vec<StyleRegion> {
        let mut done = self.done.take();
        done.append(&mut self.open.take());
        if cut > 0 {
            done.retain(|r| r.r1 < cut);
            for r in &mut done {
                r.r2 = r.r2.min(cut - 1);
            }
        }
        gostd::sort::slice(&mut done, |a, b| (a.r1, a.c1) < (b.r1, b.c1));
        let out = done
            .iter()
            .map(|r| StyleRegion {
                at: xlsx_model::area(&self.sheet, r.r1, r.c1, r.r2, r.c2),
                format: r.f.format.clone(),
            })
            .collect();
        if self.row_styled.get() || ix.is_some_and(|ix| !ix.styled_cols(c1, c2).is_empty()) {
            self.b.notes.add(
                xlsx_model::NOTE_STYLE,
                &xlsx_model::sheet_id(&self.sheet),
                "a row's or column's own format, which Excel gives the cells the file does not store, is not shown; only stored cells are listed",
            );
        }
        out
    }
}
