use crate::*;
use gostd::Result;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use xlsx_model::Entry;
use xlsx_sheet::{RawCell, Row, ScanOptions};

/// FindRequest is find's arguments and flags.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FindRequest {
    /// Query is the text searched for; "" matches every cell that has
    /// text in the view (as docx's find matches every paragraph).
    pub query: String,
    /// IgnoreCase is --ignore-case: both sides through casefold.Simple.
    pub ignore_case: bool,
    /// Sheet is --sheet ("" for every worksheet in tab order, hidden ones
    /// included).
    pub sheet: String,
    /// View is model.ViewValues (default) or model.ViewFormulas.
    pub view: xlsx_model::View,
    /// Limit is the most matches; 0 is no limit. internal/xlsx/cli passes
    /// DefaultLimit when --limit is absent.
    pub limit: i64,
}

/// Find is `xlsx find <file> <query>`.
///
/// Values view: a cell matches when model.Value.MatchText of its value
/// (after converter.value: dates, booleans and numbers as read prints
/// them) contains the query. Shared strings are searched first (survey
/// R12): on the first t="s" cell of the search, one SST.Each pass
/// records the matching item indexes in a bitset (1 bit per item); a
/// t="s" cell then matches by its index's bit, and only matching items
/// are decoded again (SST.Text) for the match's value. A search that
/// meets no t="s" cell never reads the sst.
///
/// Formulas view: a cell matches when its display formula ("=" +
/// Display, a shared child written out: converter.formulaText) contains
/// the query; cells without a formula never match, and spill members
/// (which have none) never match. The sst is never read.
///
/// Matches are in tab order, then row-major order. Each worksheet is
/// scanned with sheet.Scan (the whole sheet as the band) and forgotten
/// after. Without --sheet, a sheet that cannot be read is skipped with a
/// NotePart note at its address; non-worksheets are skipped silently
/// (the summary notes them). With --sheet, the errors are Cells'
/// (not_found, unreadable_target; a non-worksheet: no matches and a
/// NoteSheetKind note).
///
/// Limit: when a match beyond the first Limit is found the search stops
/// (at any cell, not a row boundary: a match is one cell) without it;
/// Truncated.After is the last match returned and a NoteTruncated note
/// says so. Exactly Limit matches is not a cut.
///
/// Errors: openBook's; --sheet's; nothing else.
pub fn find(input: &[u8], req: &FindRequest, opt: &Options) -> Result<FindResult> {
    let b = open_book(input, opt)?;
    let res = search(&b, req, opt);
    b.close();
    res
}

/// search is Find of the open book.
fn search(b: &Rc<Book>, req: &FindRequest, opt: &Options) -> Result<FindResult> {
    let f = Rc::new(Finder {
        book: b.clone(),
        req: req.clone(),
        matches: RefCell::default(),
        truncated: RefCell::default(),
        folded: if req.ignore_case { casefold::simple(&req.query) } else { req.query.clone() },
        bs: OnceCell::new(),
        cut: Cell::new(false),
        bytes: Cell::new(0),
        max_bytes: opt.max_output(),
    });
    if !req.sheet.is_empty() {
        let t = b.resolve("", &req.sheet);
        b.err().map_err(over_limit)?;
        if let Some(sh) = t?.sheet {
            f.scan_sheet(sh)?;
        }
    } else {
        for sh in &b.sheets {
            f.scan_sheet(sh)?;
            if f.cut.get() {
                break;
            }
        }
    }
    let notes = b.notes.list();
    b.err().map_err(over_limit)?;
    Ok(FindResult {
        base: b.base.clone(),
        values_stale: b.full_calc_on_load,
        matches: f.matches.take(),
        truncated: f.truncated.take(),
        notes,
    })
}

/// finder is one Find's state: the book, the request, the result being
/// filled, and the shared strings' match bitset. The bitset is built once
/// per Find, on the first t="s" cell of any sheet, and lives across
/// sheets (the sst's item indexes are the same for every sheet).
pub(crate) struct Finder {
    pub(crate) book: Rc<Book>,
    pub(crate) req: FindRequest,
    /// matches and truncated are the result's.
    pub(crate) matches: RefCell<Vec<Match>>,
    pub(crate) truncated: RefCell<Option<FindCut>>,
    /// folded is the query, through casefold.Simple when IgnoreCase.
    pub(crate) folded: String,
    /// bs is the set of matching shared-string indexes, once built (an
    /// unreadable sst leaves it empty).
    pub(crate) bs: OnceCell<Bitset>,
    /// cut says the limit stopped the search: no further sheet is scanned.
    pub(crate) cut: Cell<bool>,
    /// bytes is the size of the matches so far; max_bytes the output
    /// budget (Options.maxOutput).
    pub(crate) bytes: Cell<i64>,
    pub(crate) max_bytes: i64,
}

impl Finder {
    /// scanSheet searches one worksheet. With --sheet an unreadable sheet is
    /// the command's error; without, it is skipped with a NotePart note. A
    /// non-worksheet is skipped silently without --sheet, and with --sheet is
    /// an empty result with a NoteSheetKind note.
    pub(crate) fn scan_sheet(self: &Rc<Self>, sh: &SheetInfo) -> Result<()> {
        let one = !self.req.sheet.is_empty();
        let id = xlsx_model::sheet_id(&sh.name);
        if sh.kind != SheetKind::Worksheet {
            if one {
                let reason = format!("a {} has no cells to read", sheet_kind_word(sh.kind));
                self.book.notes.add(xlsx_model::NOTE_SHEET_KIND, &id, &reason);
            } else if sh.kind == SheetKind::MissingSheet {
                self.book.notes.add(xlsx_model::NOTE_PART, &id, "the sheet cannot be read");
            }
            return Ok(());
        }
        let text = self.book.sheet_text(sh);
        self.book.err().map_err(over_limit)?;
        let scanned = match text {
            Err(err) => Err(err),
            Ok(text) => {
                let (f, conv) = (self.clone(), new_converter(&self.book, &sh.name));
                let opt = ScanOptions {
                    from: 1,
                    to: xlsx_formula::MAX_ROWS,
                    row: Some(Rc::new(move |sr: &Row| f.row(&conv, sr))),
                    ..ScanOptions::default()
                };
                let scanned = xlsx_sheet::scan(text, &opt);
                self.book.err().map_err(over_limit)?;
                scanned.map(drop)
            }
        };
        self.book.forget(sh);
        if let Err(err) = scanned {
            if one {
                return Err(unreadable("--sheet", &sh.name, Some(&err)));
            }
            self.book.notes.add(xlsx_model::NOTE_PART, &id, "the sheet cannot be read");
        }
        Ok(())
    }

    /// row is sheet.Scan's callback: convert and test each cell of the row in
    /// column order, adding the matches. It returns sheet.ErrStopRows when the
    /// limit cuts.
    pub(crate) fn row(&self, conv: &Converter, sr: &Row) -> Result<()> {
        conv.ix.replace(sr.index.clone());
        for rc in &sr.cells {
            let mut val = String::new();
            if self.req.view == xlsx_model::VIEW_FORMULAS {
                let formula = conv.formula_text(rc);
                if formula.is_empty() || !self.match_(&formula) {
                    continue;
                }
                Entry { formula, ..Entry::default() }.append_json(&mut val, xlsx_model::VIEW_FORMULAS);
            } else {
                match self.cell_value(conv, rc) {
                    Some(v) if self.match_(&v.match_text()) => v.append_json(&mut val),
                    _ => continue,
                }
            }
            if self.add(xlsx_model::cell(&conv.sheet, rc.row, rc.col), val) {
                return Err(xlsx_sheet::err_stop_rows());
            }
        }
        Ok(())
    }

    /// cellValue is a cell's value in the values view. A t="s" cell is decided
    /// by the bitset first: converter.value (which decodes the item) runs only
    /// for a set bit, so a non-matching item is never decoded. A search that
    /// meets no t="s" cell never reads the sst (survey R12).
    pub(crate) fn cell_value(&self, conv: &Converter, rc: &RawCell) -> Option<xlsx_model::Value> {
        if rc.t == "s" {
            let bs = self.bs.get_or_init(|| self.build());
            if !rc.has_v || !bs.has(xlsx_sml::parse_index(&rc.v)?) {
                return None;
            }
        }
        conv.value(rc)
    }

    /// build indexes the shared strings' matching items in one SST.Each pass,
    /// once per Find (casefold.Simple on both sides when IgnoreCase).
    pub(crate) fn build(&self) -> Bitset {
        let Some(sst) = self.book.sst() else {
            return Bitset::default();
        };
        let mut bs = new_bitset(sst.len());
        let each = sst.each(&mut |i, text| {
            if self.match_(text) {
                bs.set(i);
            }
            Ok(())
        });
        match each {
            Ok(()) => bs,
            // Each reports only the callback's error, and the callback always
            // returns nil. OpenSST scanned the same text, so the tokenizer
            // cannot fail here; leave the bitset empty (no item matches).
            Err(_) => Bitset::default(),
        }
    }

    /// match reports whether text contains the query, folding text first when
    /// the search ignores case.
    pub(crate) fn match_(&self, text: &str) -> bool {
        if self.req.ignore_case { casefold::simple(text).contains(&self.folded) } else { text.contains(&self.folded) }
    }

    /// add records a match at cell with pre-encoded value val, and reports
    /// whether the limit cuts the search (the caller stops the scan).
    pub(crate) fn add(&self, cell: String, val: String) -> bool {
        let size = (cell.len() + val.len() + 24) as i64;
        let n = self.matches.borrow().len();
        let by_limit = self.req.limit > 0 && n as i64 >= self.req.limit;
        let by_size = self.bytes.get() + size > self.max_bytes;
        if (by_limit || by_size) && n > 0 {
            let after = self.matches.borrow().last().map(|m| m.cell.clone()).unwrap_or_default();
            let why = if by_limit { "at --limit".into() } else { format!("at the {} MiB output limit", self.max_bytes >> 20) };
            self.book.notes.add(xlsx_model::NOTE_TRUNCATED, &after, &format!("search stopped after {n} matches {why}"));
            self.truncated.replace(Some(FindCut { after }));
            self.cut.set(true);
            return true;
        }
        // A first match larger than the budget is still returned: one cell
        // is bounded by model.MaxText and MaxFormula.
        self.bytes.set(self.bytes.get() + size);
        self.matches.borrow_mut().push(Match { cell, value: RawJSON(val.into_bytes()) });
        false
    }
}

/// bitset is the set of matching shared-string indexes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Bitset(pub Vec<u64>);

/// newBitset returns a bitset sized for n indexes, all clear.
pub(crate) fn new_bitset(n: i64) -> Bitset {
    Bitset(vec![0; (n as usize).div_ceil(64)])
}

impl Bitset {
    /// set marks index i in the bitset.
    pub(crate) fn set(&mut self, i: i64) {
        self.0[i as usize / 64] |= 1 << (i % 64);
    }

    /// has reports whether index i is marked in the bitset.
    pub(crate) fn has(&self, i: i64) -> bool {
        i >= 0 && self.0.get(i as usize / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }
}
