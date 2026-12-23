use crate::*;
use gostd::bail;
use ooxml_splice::Text;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use xlsx_formula::{MAX_COLS, MAX_ROWS, RangeKind, column_name};

/// Sheet is one worksheet open for editing: its text, its index and the
/// overlay of the plan's edits to it.
///
/// The text an edit is made against is the base: the part's original
/// string until a structural op gives the sheet a new text (SetText), and
/// that text after. Edits are kept in the overlay until Finish (or Text)
/// flushes them, in one pass, into a splice patch over the base:
///
///   - cell edits: a new <c> element, or a deletion, by row and column;
///   - row edits: attributes of a row's start tag, by row;
///   - element edits: the whole of a top-level element other than
///     sheetData (dimension, cols, mergeCells, ...), by local name.
///
/// Reads (Cell, Each, RowAttrs, Element) see the overlay over the base, so
/// each op sees the sheet as the ops before it left it. A Sheet is used by
/// one plan and is not safe for concurrent use.
pub struct Sheet {
    pub(crate) w: Rc<Workspace>,
    pub(crate) ref_: RefCell<SheetRef>,
    pub(crate) part: Rc<opc::Part>,
    /// base is the text edits are made against (the part's original string
    /// until SetText); gen counts SetText calls.
    pub(crate) base: RefCell<Text>,
    /// current is what Text returned for the overlay as it stands (None
    /// after an edit), so it is built once per state, not once per call.
    pub(crate) current: RefCell<Option<Text>>,
    pub(crate) gen_: Cell<i64>,
    /// added is set for a part this plan added: it has no original to
    /// patch, so Finish saves its text whole (SetBytes).
    pub(crate) added: bool,
    pub(crate) ix: RefCell<Option<Rc<xlsx_sheet::Index>>>,
    pub(crate) lay: RefCell<Option<Rc<Layout>>>,
    /// live is the anchors as the edits leave them (Anchors).
    pub(crate) live: RefCell<Anchors>,
    /// arrays finds those of more than one cell by a cell they hold; None
    /// until array_at needs it.
    pub(crate) arrays: RefCell<Option<crate::arrays::Arrays>>,
    /// origStart and origEnd bound the original root's content. After the
    /// first SetText the original is not held (the part's cache is
    /// Forgotten): origHead and origTail keep the bytes before
    /// and after the root's content, and flush reads the original again
    /// (structural memory stays within 3 N: the current text, the
    /// kernel's output and the builder at most, never the original too).
    pub(crate) orig_start: i64,
    pub(crate) orig_end: i64,
    pub(crate) orig_head: RefCell<String>,
    pub(crate) orig_tail: RefCell<String>,
    pub(crate) cells: RefCell<BTreeMap<CellKey, PendingCell>>,
    pub(crate) rows: RefCell<BTreeMap<i64, Vec<AttrEdit>>>,
    pub(crate) elems: RefCell<BTreeMap<String, String>>,
    /// cache is the last row located in the base.
    pub(crate) cache: RefCell<Option<Rc<RowCache>>>,
    /// held is what the plan's inserts pushed past the grid (Held).
    pub(crate) held: RefCell<Option<Rc<Held>>>,
    /// split holds, by number, the damaged rows of the base with edits and
    /// the operation that first edited each (note_split).
    split: RefCell<BTreeMap<i64, i64>>,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CellKey {
    pub(crate) row: i32,
    pub(crate) col: i32,
}

/// pendingCell is a cell edit: its new <c>, or a deletion. It holds the
/// cell's bytes only: the RawCell it reads as is parsed again when an op
/// reads it (Cell, Each). Keeping the RawCell
/// held about 450 bytes a cell beside the 50 of its XML (a RawCell's
/// decoded strings point into the minimal worksheet parseCell builds),
/// so range.set over 1.6 million cells held 1.9 GB (docs/design.md, xlsx
/// scaling).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PendingCell {
    pub(crate) xml: Box<str>,
    pub(crate) del: bool,
    /// fills is set for a cell that is not empty: the dimension grows
    /// to cover it (grownDimension).
    pub(crate) fills: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RowCache {
    pub(crate) num: i64,
    pub(crate) found: bool,
    pub(crate) span: RowSpan,
    pub(crate) cells: Vec<CellSpan>,
    /// sorted says cells ascend strictly by column, so that one is found
    /// by binary search.
    pub(crate) sorted: bool,
    pub(crate) other: i64,
}

impl RowCache {
    /// split reports whether the row is damaged: a cell follows a child that
    /// is not a cell, which is where a new last cell goes.
    fn split(&self) -> bool {
        self.cells.last().is_some_and(|c| c.start > self.other)
    }
}

/// AttrEdit sets attribute Name to Value, or removes it when Remove.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttrEdit {
    pub name: String,
    pub value: String,
    pub remove: bool,
}

/// Cell is one cell as the plan's ops so far leave it.
///
/// (Go: `Cell`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EditCell {
    pub row: i64,
    pub col: i64,
    /// Exists is false for a cell the sheet does not hold (no <c>).
    pub exists: bool,
    /// Raw is the cell as stored (sheet.RawCell). Its Master and In
    /// fields are 0: shared groups and arrays are read from Index.
    pub raw: xlsx_sheet::RawCell,
    /// XML is the cell's <c> element as it stands ("" when it does not
    /// exist, and in Each, which does not copy it).
    pub xml: String,
}

/// openSheet opens ref's part: one sheet.Scan for the index, then the
/// layout. A part that is not well formed, not a worksheet, or that Scan
/// had to skip rows or cells of is *Unreadable.
///
/// The sheet's base is the part's own text, shared with it: it goes when the
/// part forgets it (Release, Drop) and the sheet does or is given a new text.
pub(crate) fn open_sheet(w: &Rc<Workspace>, ref_: &SheetRef) -> gostd::Result<Rc<Sheet>> {
    let target = xlsx_model::sheet_id(&ref_.name);
    let unreadable = |e: gostd::Error| {
        gostd::Error::of(Unreadable {
            target: target.clone(),
            detail: e.to_string(),
        })
    };
    let part = w.pkg.part(&ref_.part).map_err(unreadable)?;
    let original = part.original_shared().map_err(|e| {
        if e.is(&opc::err_limit()) {
            e
        } else {
            unreadable(e)
        }
    })?;
    let added = original.is_none();
    let src: Text = match original {
        Some(src) => {
            src.text().map_err(|e| unreadable(not_utf8(&part, e)))?;
            drop(src);
            part.original_rc()?.unwrap_or_default()
        }
        // A part this plan added (sheet.add): edited in memory and saved
        // whole at Finish.
        None => String::from_utf8(part.bytes().map_err(unreadable)?)
            .map_err(|e| unreadable(gostd::errorf!("{e}")))?
            .into(),
    };
    let mut s = Sheet {
        w: w.clone(),
        ref_: RefCell::new(ref_.clone()),
        part,
        base: Default::default(),
        current: Default::default(),
        gen_: Cell::new(0),
        added,
        ix: Default::default(),
        lay: Default::default(),
        orig_start: 0,
        orig_end: 0,
        orig_head: Default::default(),
        orig_tail: Default::default(),
        cells: Default::default(),
        rows: Default::default(),
        elems: Default::default(),
        cache: Default::default(),
        held: Default::default(),
        live: Default::default(),
        arrays: Default::default(),
        split: Default::default(),
    };
    s.index_(src)?;
    let lay = s.layout();
    (s.orig_start, s.orig_end) = (lay.content_start, lay.content_end);
    Ok(Rc::new(s))
}

/// not_utf8 is the detail of a worksheet part that is not UTF-8, err being
/// what tokenizing it gives: a root before the fault that is not a worksheet
/// is seen first.
fn not_utf8(part: &opc::Part, err: gostd::Error) -> gostd::Error {
    let bytes = part.original().unwrap_or_default();
    let valid = bytes.utf8_chunks().next().map_or("", |c| c.valid());
    match xlsx_sheet::scan(valid, &Default::default()) {
        Err(e) if e.is(&xlsx_sheet::err_not_worksheet()) => {
            gostd::errors::new("the part is not a worksheet")
        }
        _ => gostd::errorf!("the worksheet is not well-formed XML: {err}"),
    }
}

/// slice is s[start..end] for offsets the xml scanner gave.
pub(crate) fn slice(s: &str, start: i64, end: i64) -> &str {
    &s[start as usize..end as usize]
}

impl Sheet {
    /// layout returns the layout of the base.
    pub(crate) fn layout(&self) -> Rc<Layout> {
        self.lay.borrow().clone().unwrap_or_default()
    }

    /// base_index returns the index of the base.
    pub(crate) fn base_index(&self) -> Rc<xlsx_sheet::Index> {
        self.ix.borrow().clone().unwrap_or_default()
    }

    /// base_text returns the base.
    pub(crate) fn base_text(&self) -> Text {
        self.base.borrow().clone()
    }

    /// pending reports whether the overlay holds edits over the base.
    pub(crate) fn pending(&self) -> bool {
        !self.cells.borrow().is_empty()
            || !self.rows.borrow().is_empty()
            || !self.elems.borrow().is_empty()
    }

    /// edited drops the text built for the overlay, which changes now.
    fn edited(&self) {
        self.current.take();
    }

    /// index scans text and finds its layout, making it the base.
    pub(crate) fn index_(&self, text: impl Into<Text>) -> gostd::Result<()> {
        let text = text.into().shared();
        let target = xlsx_model::sheet_id(&self.name());
        let skipped = RefCell::new(String::new());
        let opt = xlsx_sheet::ScanOptions {
            problem: Some(Rc::new(|p, row, _, detail: &str| {
                let mut first = skipped.borrow_mut();
                // mergeCells is read by the ops that need it.
                if first.is_empty() && p != xlsx_sheet::PROBLEM_MERGE {
                    *first = if row > 0 {
                        format!("row {row}: {detail}")
                    } else {
                        detail.to_string()
                    };
                }
            })),
            ..Default::default()
        };
        let unreadable = |detail: String| {
            gostd::Error::of(Unreadable {
                target: target.clone(),
                detail,
            })
        };
        let ix = xlsx_sheet::scan(&text, &opt).map_err(|e| {
            unreadable(if e.is(&xlsx_sheet::err_not_worksheet()) {
                "the part is not a worksheet".to_string()
            } else {
                format!("the worksheet is not well-formed XML: {e}")
            })
        })?;
        if !skipped.borrow().is_empty() {
            return Err(unreadable(format!(
                "rows or cells are out of order or outside the grid ({})",
                skipped.borrow()
            )));
        }
        let lay = locate_layout(&text, &ix).map_err(|e| unreadable(e.to_string()))?;
        self.base.replace(text);
        self.live.replace(Rc::new(ix.anchors().into()));
        self.arrays.take();
        self.ix.replace(Some(ix));
        self.lay.replace(Some(Rc::new(lay)));
        self.cells.take();
        self.rows.take();
        self.elems.take();
        self.cache.take();
        self.split.take();
        self.current.take();
        Ok(())
    }

    /// Name returns the sheet's name.
    pub fn name(&self) -> String {
        self.ref_.borrow().name.clone()
    }

    /// Ref returns the sheet's workbook entry.
    pub fn ref_(&self) -> SheetRef {
        self.ref_.borrow().clone()
    }

    /// PartName returns the sheet's part name.
    pub fn part_name(&self) -> String {
        self.ref_.borrow().part.clone()
    }

    /// Index returns the index of the base. It does not see the overlay:
    /// shared-formula masters, array anchors, merges and the used range are
    /// those of the base text (the original, or the last SetText).
    pub fn index(&self) -> Option<Rc<xlsx_sheet::Index>> {
        self.ix.borrow().clone()
    }

    /// Prefix returns the prefix new elements of this sheet take, with its
    /// colon ("x:"), or "" for the default namespace.
    pub fn prefix(&self) -> String {
        self.layout().prefix.clone()
    }

    /// RootDeclarations returns the worksheet root's namespace declarations
    /// as written (` xmlns="…" xmlns:r="…"`): an element Element returns is
    /// well formed inside a root carrying them (its r:id, x14ac: and other
    /// prefixes are declared there).
    pub fn root_declarations(&self) -> String {
        self.layout().decls.clone()
    }

    /// Namespace returns the sheet's main namespace (Transitional or Strict).
    pub fn namespace(&self) -> String {
        self.layout().ns.clone()
    }

    /// dirty reports whether the sheet has pending edits to write.
    pub(crate) fn dirty(&self) -> bool {
        self.added || self.gen_.get() > 0 || self.pending()
    }
}

/// inGrid reports whether row and col lie inside the worksheet grid.
pub(crate) fn in_grid(row: i64, col: i64) -> bool {
    (1..=MAX_ROWS).contains(&row) && (1..=MAX_COLS).contains(&col)
}

impl Sheet {
    /// locate returns the base's row num, using the one-row cache.
    pub(crate) fn locate(&self, num: i64) -> gostd::Result<Rc<RowCache>> {
        if let Some(c) = self.cache.borrow().as_ref().filter(|c| c.num == num) {
            return Ok(c.clone());
        }
        let mut c = RowCache {
            num,
            ..Default::default()
        };
        let ix = self.base_index();
        let (i, found) = find_row(&ix, num);
        if found {
            let base = self.base_text();
            c.found = true;
            c.span = locate_row(&base, &ix, i).map_err(|e| self.unreadable(&e))?;
            (c.cells, c.other) = row_children(&base, c.span).map_err(|e| self.unreadable(&e))?;
            c.sorted = c.cells.is_sorted_by(|a, b| a.col < b.col);
        }
        let c = Rc::new(c);
        self.cache.replace(Some(c.clone()));
        Ok(c)
    }

    /// note_split remembers the operation that first edits row num when the
    /// row, which its caller has just read, is damaged.
    fn note_split(&self, num: i64) {
        if self
            .cache
            .borrow()
            .as_ref()
            .is_some_and(|c| c.num == num && c.split())
        {
            self.split
                .borrow_mut()
                .entry(num)
                .or_insert(self.w.op.get());
        }
    }

    /// split_row is the refusal of edits that a damaged row num has no place
    /// for: writing them would drop or repeat some of its content.
    fn split_row(&self, num: i64) -> gostd::Error {
        self.w.at_fault.set(self.split.borrow().get(&num).copied());
        self.unreadable(&gostd::errorf!(
            "row {num}: a cell follows content that is not a cell"
        ))
    }

    /// unreadable wraps err as an Unreadable for this sheet and returns it.
    pub(crate) fn unreadable(&self, err: &gostd::Error) -> gostd::Error {
        gostd::Error::of(Unreadable {
            target: xlsx_model::sheet_id(&self.name()),
            detail: err.to_string(),
        })
    }

    /// Cell returns cell (row, col) as the overlay over the base leaves it.
    /// Cost: the row's bytes in the base (the last row is cached), and a scan
    /// of the cell's own bytes.
    pub fn cell(&self, row: i64, col: i64) -> gostd::Result<EditCell> {
        let mut out = self.lookup(row, col)?;
        if out.exists {
            out.raw = self
                .parse_cell(row, col, &out.xml)
                .map_err(|e| self.unreadable(&e))?;
        }
        Ok(out)
    }

    /// lookup is Cell without the parse: Exists and XML, Raw left zero. The
    /// base was scanned whole when it was indexed and a pending cell when it
    /// was set, so an edit that rewrites the cell's bytes (and parses what it
    /// writes) needs no parse of the old ones.
    pub(crate) fn lookup(&self, row: i64, col: i64) -> gostd::Result<EditCell> {
        if !in_grid(row, col) {
            bail!("edit: cell {row},{col} is outside the grid");
        }
        if let Some(p) = self.cells.borrow().get(&CellKey {
            row: row as i32,
            col: col as i32,
        }) {
            return Ok(EditCell {
                row,
                col,
                exists: !p.del,
                xml: p.xml.to_string(),
                ..Default::default()
            });
        }
        self.base_cell(row, col)
    }

    /// baseCell is lookup in the base alone, under the overlay's edits.
    pub(crate) fn base_cell(&self, row: i64, col: i64) -> gostd::Result<EditCell> {
        let rc = self.locate(row)?;
        let at = if rc.sorted {
            rc.cells.binary_search_by_key(&col, |c| c.col).ok()
        } else {
            rc.cells.iter().position(|c| c.col == col)
        };
        let mut out = EditCell {
            row,
            col,
            ..Default::default()
        };
        if let Some(i) = at {
            out.exists = true;
            out.xml = slice(&self.base_text(), rc.cells[i].start, rc.cells[i].end).to_string();
        }
        Ok(out)
    }

    /// parseCell reads one <c> element of this sheet as a RawCell, by
    /// scanning it inside a minimal worksheet in the sheet's namespace and
    /// prefix. It fails when xml is not exactly one well-formed cell at (row,
    /// col).
    pub(crate) fn parse_cell(
        &self,
        row: i64,
        col: i64,
        xml: &str,
    ) -> gostd::Result<xlsx_sheet::RawCell> {
        let lay = self.layout();
        let p = &lay.prefix;
        let doc = format!(
            "<{p}worksheet {}=\"{}\"><{p}sheetData><{p}row r=\"{row}\">{xml}</{p}row></{p}sheetData></{p}worksheet>",
            xmlns_for(p),
            lay.ns
        );
        let got = RefCell::new(Vec::new());
        let problem = RefCell::new(String::new());
        let opt = xlsx_sheet::ScanOptions {
            from: row,
            to: row,
            row: Some(Rc::new(|r: &xlsx_sheet::Row| {
                got.borrow_mut().extend_from_slice(&r.cells);
                Ok(())
            })),
            problem: Some(Rc::new(|_, _, _, d: &str| {
                *problem.borrow_mut() = d.to_string()
            })),
            ..Default::default()
        };
        xlsx_sheet::scan_small(&doc, &opt)
            .map_err(|e| gostd::errorf!(wrap e; "edit: cell XML: {e}"))?;
        if !problem.borrow().is_empty() {
            bail!("edit: cell XML: {}", problem.borrow());
        }
        let mut got = got.take();
        if got.len() == 1
            && let Some(mut c) = got.pop()
            && c.row == row
        {
            // A cell stored without r (its position implied by its order,
            // valid OOXML) reads as column 1 on its own: it is at col.
            if c.col != col && !has_r(xml) {
                c.col = col;
            }
            if c.col == col {
                return Ok(c);
            }
        }
        bail!(
            "edit: cell XML is not one cell at {}{row}",
            column_name(col)
        )
    }
}

/// hasR reports whether the start tag of the cell XML x has an r attribute.
pub(crate) fn has_r(x: &str) -> bool {
    match ooxml_xmlscan::next(x, 0) {
        Err(_) => true, // not a tag: let the caller's check refuse it
        Ok(n) => ooxml_xmlscan::find_attr(x, n, "r").is_some(),
    }
}

impl Sheet {
    /// Each calls fn for every cell in rows r1..r2 and columns c1..c2 that
    /// exists as the overlay over the base leaves it, in row-major order. It
    /// scans the base once (sheet.Scan with that band), or only the band's
    /// rows when they are a small part of it (band_part); Cell.XML is empty.
    /// fn's error stops the walk and is returned.
    pub fn each(
        &self,
        r1: i64,
        c1: i64,
        r2: i64,
        c2: i64,
        fn_: &mut dyn FnMut(&EditCell) -> gostd::Result<()>,
    ) -> gostd::Result<()> {
        let mut pend = Vec::new();
        let clamp = |x: i64| x.clamp(0, i64::from(i32::MAX)) as i32;
        if r1 <= r2 {
            let band = CellKey {
                row: clamp(r1),
                col: 0,
            }..=CellKey {
                row: clamp(r2),
                col: i32::MAX,
            };
            pend.extend(
                self.cells
                    .borrow()
                    .range(band)
                    .map(|(k, _)| *k)
                    .filter(|k| (c1..=c2).contains(&i64::from(k.col))),
            );
        }
        // The position in pend and fn_: used by the scan's callback, then after it.
        let state = RefCell::new((0, fn_));
        let emit_pending = |before: CellKey| -> gostd::Result<()> {
            let (next, fn_) = &mut *state.borrow_mut();
            while let Some(k) = pend.get(*next).copied().filter(|k| *k < before) {
                *next += 1;
                let p = self.cells.borrow().get(&k).cloned().unwrap_or_default();
                if p.del {
                    continue;
                }
                let (row, col) = (i64::from(k.row), i64::from(k.col));
                let raw = self
                    .parse_cell(row, col, &p.xml)
                    .map_err(|e| self.unreadable(&e))?;
                fn_(&EditCell {
                    row,
                    col,
                    exists: true,
                    raw,
                    xml: String::new(),
                })?;
            }
            Ok(())
        };
        let opt = xlsx_sheet::ScanOptions {
            from: r1,
            to: r2,
            col_from: c1,
            col_to: c2,
            row: Some(Rc::new(|r: &xlsx_sheet::Row| {
                for rc in &r.cells {
                    let k = CellKey {
                        row: rc.row as i32,
                        col: rc.col as i32,
                    };
                    emit_pending(k)?;
                    let (next, fn_) = &mut *state.borrow_mut();
                    if pend.get(*next) == Some(&k) {
                        continue; // the overlay's version is emitted by emit_pending
                    }
                    let raw = xlsx_sheet::RawCell {
                        master: 0,
                        in_: 0,
                        ..rc.clone()
                    };
                    fn_(&EditCell {
                        row: rc.row,
                        col: rc.col,
                        exists: true,
                        raw,
                        xml: String::new(),
                    })?;
                }
                Ok(())
            })),
            ..Default::default()
        };
        match self.band_part(r1, r2) {
            None => drop(xlsx_sheet::scan(&self.base_text(), &opt)?),
            Some(part) if part.is_empty() => {}
            Some(part) => drop(xlsx_sheet::scan(&part, &opt)?),
        }
        emit_pending(CellKey {
            row: MAX_ROWS as i32 + 1,
            col: 0,
        })
    }

    /// SetCell makes xml, one <c> element in this sheet's prefix whose r is
    /// (row, col), the cell at (row, col); xml "" deletes the cell. The
    /// element is scanned now (an error for anything but one well-formed
    /// cell at that position), so a bad edit fails at its op, never at save.
    /// It marks the workspace's recalculation state: values, and formulas
    /// when the old or the new cell has a formula. Cost: the cell's row in
    /// the base (cached) and the new bytes; nothing is written until Finish.
    pub fn set_cell(&self, row: i64, col: i64, xml: &str) -> gostd::Result<()> {
        self.set_cell_(row, col, xml, true)
    }

    /// setCell is SetCell; values false leaves the recalculation state alone
    /// (a style or a cached value changed, not a value).
    pub(crate) fn set_cell_(
        &self,
        row: i64,
        col: i64,
        xml: &str,
        values: bool,
    ) -> gostd::Result<()> {
        if !in_grid(row, col) {
            bail!("edit: cell {row},{col} is outside the grid");
        }
        self.set_cell_over(&self.cell(row, col)?, xml, values)
    }

    /// setCellOver is setCell for the cell old, which the caller has just
    /// read with Cell, or with lookup when values is false (old.Raw is read
    /// only to mark the recalculation state), and not changed since: the
    /// cell is not looked up and parsed a second time.
    pub(crate) fn set_cell_over(
        &self,
        old: &EditCell,
        xml: &str,
        values: bool,
    ) -> gostd::Result<()> {
        let (row, col) = (old.row, old.col);
        if !in_grid(row, col) {
            bail!("edit: cell {row},{col} is outside the grid");
        }
        let k = CellKey {
            row: row as i32,
            col: col as i32,
        };
        if xml.is_empty() {
            if !old.exists {
                return Ok(());
            }
            if self.restores(k, "")? {
                self.anchor_edited(k, &Default::default());
                return Ok(());
            }
            self.edited();
            self.note_split(row);
            self.cells.borrow_mut().insert(
                k,
                PendingCell {
                    del: true,
                    ..Default::default()
                },
            );
            self.anchor_edited(k, &Default::default());
            if values {
                self.mark(old.raw.f.present);
            }
            return Ok(());
        }
        let raw = self.parse_cell(row, col, xml)?;
        if old.exists && old.xml == xml {
            return Ok(());
        }
        if !self.restores(k, xml)? {
            self.edited();
            self.note_split(row);
            self.cells.borrow_mut().insert(
                k,
                PendingCell {
                    xml: xml.into(),
                    del: false,
                    fills: !raw.empty(),
                },
            );
        }
        self.anchor_edited(k, &raw);
        if values {
            self.mark(old.raw.f.present || raw.f.present);
        }
        Ok(())
    }

    /// restores reports whether xml ("" for no cell) is the cell at k as
    /// the base holds it (or reads the same, sameMarkup), after an earlier edit of this plan changed it, and
    /// if so drops that edit: the base's own bytes for the cell stand again
    /// (rulings R2(b)) and the dimension does not grow for it. A cell the
    /// overlay holds no edit for is the base's already (the caller compared
    /// it with the base).
    pub(crate) fn restores(&self, k: CellKey, xml: &str) -> gostd::Result<bool> {
        if !self.cells.borrow().contains_key(&k) {
            return Ok(false);
        }
        let base = self.base_cell(i64::from(k.row), i64::from(k.col))?;
        if base.exists == xml.is_empty() || !same_markup(&base.xml, xml) {
            return Ok(false);
        }
        self.edited();
        self.cells.borrow_mut().remove(&k);
        Ok(true)
    }

    /// mark records a value or formula change in the workspace recalculation state.
    pub(crate) fn mark(&self, formulas: bool) {
        if formulas {
            self.w.mark_formulas();
        } else {
            self.w.mark_values();
        }
    }

    /// RowAttrs returns the attributes of row num's start tag as the overlay
    /// leaves them (decoded values, in order) and whether the row exists in
    /// the base or has edits.
    pub fn row_attrs(&self, num: i64) -> gostd::Result<Option<Vec<AttrEdit>>> {
        let rc = self.locate(num)?;
        let mut out = Vec::new();
        if rc.found {
            let base = self.base_text();
            let n = ooxml_xmlscan::next(&base, rc.span.start)
                .map_err(|_| self.unreadable(&err_lex()))?;
            out.extend(ooxml_xmlscan::attrs(&base, n).map(|a| AttrEdit {
                name: a.name(&base).to_string(),
                value: a.value(&base).into_owned(),
                remove: false,
            }));
        }
        let edits = self.rows.borrow().get(&num).cloned().unwrap_or_default();
        if !rc.found && edits.is_empty() {
            return Ok(None);
        }
        Ok(Some(apply_attr_edits(&out, &edits)))
    }
}

/// applyAttrEdits returns attrs with edits applied, in order.
pub(crate) fn apply_attr_edits(as_: &[AttrEdit], edits: &[AttrEdit]) -> Vec<AttrEdit> {
    let mut out = as_.to_vec();
    for e in edits {
        match out.iter().position(|a| a.name == e.name) {
            Some(i) if e.remove => {
                out.remove(i);
            }
            None if e.remove => {}
            Some(i) => out[i].value = e.value.clone(),
            None => out.push(AttrEdit {
                name: e.name.clone(),
                value: e.value.clone(),
                remove: false,
            }),
        }
    }
    out
}

impl Sheet {
    /// SetRowAttrs edits attributes of row num's start tag (row.format: ht,
    /// customHeight, hidden; a row style: s, customFormat). r cannot be
    /// edited. A row the sheet does not hold is created (with r and the
    /// edits) at Finish. Values are checked when the row is written; names
    /// and values must be XML.
    pub fn set_row_attrs(&self, num: i64, edits: &[AttrEdit]) -> gostd::Result<()> {
        if !(1..=MAX_ROWS).contains(&num) {
            bail!("edit: row {num} is outside the grid");
        }
        if edits.iter().any(|e| e.name == "r") {
            bail!("edit: a row's r is not edited");
        }
        self.edited();
        self.note_split(num);
        self.rows
            .borrow_mut()
            .entry(num)
            .or_default()
            .extend_from_slice(edits);
        Ok(())
    }

    /// Element returns the top-level element local of the sheet (dimension,
    /// cols, mergeCells, conditionalFormatting, ...) as the overlay leaves
    /// it: every occurrence's bytes, concatenated in document order, and
    /// whether there is one. sheetData is refused.
    pub fn element(&self, local: &str) -> gostd::Result<Option<String>> {
        if local == "sheetData" {
            bail!("edit: sheetData is edited by cells and rows");
        }
        if let Some(x) = self.elems.borrow().get(local) {
            return Ok(Some(x.clone()).filter(|x| !x.is_empty()));
        }
        let lay = self.layout();
        let occ = lay.element(local);
        if occ.is_empty() {
            return Ok(None);
        }
        let base = self.base_text();
        Ok(Some(
            occ.iter().map(|c| slice(&base, c.start, c.end)).collect(),
        ))
    }

    /// SetElement replaces every occurrence of the top-level element local
    /// with xml (one or more whole elements in the sheet's prefix, written
    /// where the first occurrence was), inserts it where the worksheet's
    /// schema order puts it when there is none, or removes every occurrence
    /// when xml is "". xml is checked for well-formedness now. sheetData and
    /// elements the worksheet schema does not list are refused.
    pub fn set_element(&self, local: &str, xml: &str) -> gostd::Result<()> {
        if local == "sheetData" {
            bail!("edit: sheetData is edited by cells and rows");
        }
        if worksheet_rank(local).is_none() {
            bail!("edit: {local} is not a worksheet child");
        }
        if !xml.is_empty() {
            let lay = self.layout();
            let p = &lay.prefix;
            let doc = format!("<{p}worksheet{}>{xml}</{p}worksheet>", lay.decls);
            ooxml_tree::check(doc.as_bytes())
                .map_err(|e| gostd::errorf!(wrap e; "edit: {local}: {e}"))?;
        }
        self.edited();
        if self.base_element(local).unwrap_or_default() == xml {
            // What the base holds (Element concatenates its occurrences
            // without what lies between them): the base's own bytes stay,
            // whitespace between occurrences included (rulings R2(b)).
            self.elems.borrow_mut().remove(local);
        } else {
            self.elems
                .borrow_mut()
                .insert(local.to_string(), xml.to_string());
        }
        Ok(())
    }

    /// Text returns the sheet's whole current text: the overlay flushed into
    /// the base. Structural ops read it, rewrite it in one pass and give the
    /// result to SetText. It costs a copy of the text when the overlay is not
    /// empty.
    pub fn text(&self) -> gostd::Result<Text> {
        if !self.pending() {
            return Ok(self.base_text());
        }
        if let Some(text) = &*self.current.borrow() {
            return Ok(text.clone());
        }
        let p = self.build_patch(false)?;
        let text = if p.empty() {
            self.base_text()
        } else {
            p.check()
                .map_err(|e| gostd::errorf!(wrap e; "edit: {}: {e}", self.part_name()))?;
            Text::from(p.string()).shared()
        };
        self.current.replace(Some(text.clone()));
        Ok(text)
    }

    /// SetText makes text the sheet's new base (a structural op's rewrite of
    /// Text). The overlay is dropped (Text included it) and the base is
    /// scanned and indexed again; a text that is not a well-formed worksheet
    /// with ordered rows and cells is an error and changes nothing. It marks
    /// values and formulas (the structure changed).
    pub fn set_text(&self, text: impl Into<Text>) -> gostd::Result<()> {
        let was = self.base_text();
        self.index_(text)
            .map_err(|e| gostd::errorf!(wrap e; "edit: rewritten {}: {e}", self.part_name()))?;
        if self.gen_.get() == 0 && !self.added {
            self.orig_head
                .replace(slice(&was, 0, self.orig_start).to_string());
            self.orig_tail
                .replace(slice(&was, self.orig_end, was.len() as i64).to_string());
            self.part.forget();
        }
        self.gen_.set(self.gen_.get() + 1);
        self.w.mark_formulas();
        Ok(())
    }

    /// DefaultStyle is the style a new cell at (row, col) takes (survey R4):
    /// the row's s when the row has customFormat, else the s of the cols/col
    /// that covers col, else 0.
    pub fn default_style(&self, row: i64, col: i64) -> gostd::Result<i64> {
        let (mut custom, mut style) = (false, 0);
        for a in self.row_attrs(row)?.unwrap_or_default() {
            match a.name.as_str() {
                "customFormat" => custom = a.value == "1" || a.value == "true",
                "s" => style = gostd::strconv::atoi_value(&a.value).0,
                _ => {}
            }
        }
        if custom {
            return Ok(style);
        }
        let Some(cols) = self.element("cols")? else {
            return Ok(0);
        };
        let mut i = 0;
        while i < cols.len() as i64 {
            let n = ooxml_xmlscan::next(&cols, i).map_err(|_| self.unreadable(&err_lex()))?;
            i = n.end;
            if !n.is_element() || n.local(&cols) != "col" {
                continue;
            }
            let attr = |name: &str| {
                ooxml_xmlscan::find_attr(&cols, n, name)
                    .map_or(Cow::Borrowed(""), |a| a.value(&cols))
            };
            if let (Ok(lo), Ok(hi)) = (
                gostd::strconv::atoi(&attr("min")),
                gostd::strconv::atoi(&attr("max")),
            ) && (lo..=hi).contains(&col)
            {
                return Ok(gostd::strconv::atoi_value(&attr("style")).0);
            }
        }
        Ok(0)
    }

    /// flush writes the overlay into the part at Finish: a patch over the
    /// original when no SetText ran, else one replacement of the original
    /// root's content with the current text's. The replaced spans are
    /// declared spliced.
    #[cfg(test)]
    pub(crate) fn flush(&self) -> gostd::Result<()> {
        self.write(false)
    }

    /// write is flush; final is buildPatch's (the workspace's Finish).
    pub(crate) fn write(&self, final_: bool) -> gostd::Result<()> {
        if !self.dirty() {
            return Ok(());
        }
        let mut p = self.build_patch(final_)?;
        let part = self.part_name();
        if self.added {
            p.check()
                .map_err(|e| gostd::errorf!(wrap e; "edit: {part}: {e}"))?;
            self.w.core.declare_part(&part);
            self.part.set_bytes(p.string().as_bytes());
            return Ok(());
        }
        if self.gen_.get() > 0 {
            let text = if p.empty() {
                self.base_text()
            } else {
                Text::from(p.string()).shared()
            };
            p = self.over_original(&text)?;
            if p.empty() {
                // The rewrite reads as the original does: the original's
                // bytes stand, over any patch an earlier flush set.
                return self.part.set_patch(&p);
            }
        }
        if p.empty() {
            return Ok(());
        }
        self.w.declare_spliced(&part, &p.spans());
        self.part.set_patch(&p)
    }

    /// overOriginal expresses text, a rewrite of the original, as a patch
    /// over the original (read again from the part) replacing the root's
    /// content; an empty patch when the content reads as the original's
    /// (sameMarkup). Everything outside the root's content (the prolog, the
    /// root's start and end tags) must be unchanged.
    pub(crate) fn over_original(&self, text: &Text) -> gostd::Result<Rc<ooxml_splice::Patch>> {
        let mut i = 0;
        let root = loop {
            let n = ooxml_xmlscan::next(text, i).map_err(|_| err_lex())?;
            if n.kind == ooxml_xmlscan::Kind::StartTag {
                break n;
            }
            i = n.end;
        };
        let (content_end, _) = ooxml_xmlscan::element_end(text, root).map_err(|_| err_lex())?;
        let content = text.slice(root.end, content_end);
        let tail = slice(text, content_end, text.len() as i64);
        let orig = self.part.original_rc()?.unwrap_or_default();
        let (start, stop) = (self.orig_start as usize, self.orig_end as usize);
        let was_head = self.orig_head.borrow().clone();
        let was_tail = self.orig_tail.borrow().clone();
        if slice(text, 0, root.end) != was_head
            || tail != was_tail
            || orig.get(..start) != Some(&*was_head)
            || orig.get(stop..) != Some(&*was_tail)
        {
            bail!(
                "edit: {}: a rewrite changed the worksheet outside its root's content",
                self.part_name()
            );
        }
        // The original was scanned in full when the sheet was opened.
        let p = ooxml_splice::new_well_formed(orig.clone());
        if !same_markup(&orig[start..stop], &content) {
            p.replace(self.orig_start, self.orig_end, content)?;
        }
        // Otherwise it was moved and moved back (rulings R2(b)): no edit, so
        // the input's own bytes are kept.
        Ok(p)
    }

    /// buildPatch turns the overlay into a patch over the base. final (the
    /// workspace's Finish, after which nothing reads or edits the sheet)
    /// takes each row's cell edits out of the overlay as the row is patched,
    /// so the edits' bytes the patch does not reference are freed as it is
    /// built rather than held beside it.
    pub(crate) fn build_patch(&self, final_: bool) -> gostd::Result<Rc<ooxml_splice::Patch>> {
        // index_ scanned the base in full (sheet::scan), so it is proved well
        // formed and check stops after the last span.
        let p = ooxml_splice::new_well_formed(self.base_text());
        let dim = self.grown_dimension()?;
        let elems = self.elems.take();
        let patched = self.patch_elements(&p, &elems, dim.as_deref());
        self.elems.replace(elems);
        patched?;
        self.patch_rows(&p, final_)?;
        Ok(p)
    }

    /// grownDimension is the dimension element widened to the cells the
    /// overlay filled, when the sheet stores a dimension, no op set it and it
    /// grows; computed afresh at every flush, never stored. It never shrinks
    /// (that needs the whole sheet's used range).
    pub(crate) fn grown_dimension(&self) -> gostd::Result<Option<String>> {
        let mut b = xlsx_sheet::Bounds::default();
        for (k, c) in self.cells.borrow().iter() {
            if c.fills {
                b.add(i64::from(k.row), i64::from(k.col));
            }
        }
        if !b.ok || self.elems.borrow().contains_key("dimension") {
            return Ok(None);
        }
        let lay = self.layout();
        let Some(first) = lay.children.iter().find(|c| c.local == "dimension") else {
            return Ok(None);
        };
        let base = self.base_text();
        let n = ooxml_xmlscan::next(&base, first.start).map_err(|_| self.unreadable(&err_lex()))?;
        let ref_ =
            ooxml_xmlscan::find_attr(&base, n, "ref").map_or(Cow::Borrowed(""), |a| a.value(&base));
        if let Some(r) = xlsx_formula::parse_range(&ref_).filter(|r| r.kind == RangeKind::Cells) {
            let (r1, c1, r2, c2) = r.bounds();
            b.add(r1, c1);
            b.add(r2, c2);
        }
        let corner = |row, col| xlsx_formula::FormulaCell {
            row,
            col,
            ..Default::default()
        };
        let area = xlsx_formula::Range {
            kind: RangeKind::Cells,
            from: corner(b.r1, b.c1),
            to: corner(b.r2, b.c2),
            single: b.r1 == b.r2 && b.c1 == b.c2,
        }
        .string();
        if area == ref_ {
            return Ok(None);
        }
        let mut w = ooxml_splice::Writer::default();
        w.start(&format!("{}dimension", lay.prefix));
        w.attr("ref", &area);
        w.end();
        w.string().map(Some)
    }

    /// patchElements writes the element edits, in schema order so that
    /// insertions at one point land in order.
    pub(crate) fn patch_elements(
        &self,
        p: &ooxml_splice::Patch,
        elems: &BTreeMap<String, String>,
        dim: Option<&str>,
    ) -> gostd::Result<()> {
        let lay = self.layout();
        let mut edits: Vec<(&str, &str)> = elems
            .iter()
            .map(|(l, x)| (l.as_str(), x.as_str()))
            .collect();
        edits.extend(dim.map(|x| ("dimension", x)));
        edits.sort_by_key(|(l, _)| worksheet_rank(l).unwrap_or_default());
        for (l, x) in edits {
            let occ = lay.element(l);
            if occ.is_empty() {
                if !x.is_empty() {
                    let at = lay.insert_point(l)?;
                    p.replace(at, at, x.to_string())?;
                }
                continue;
            }
            // Occurrences that touch (one ends where the next starts, as the
            // conditionalFormatting elements Excel writes do) are replaced as
            // one span: a run of empty replacements, one per element, would
            // make the patch's junction check quadratic in the run.
            let mut repl = x;
            for run in occ.chunk_by(|a, b| a.end == b.start) {
                p.replace(run[0].start, run[run.len() - 1].end, repl.to_string())?;
                repl = "";
            }
        }
        Ok(())
    }
}

/// rowEdit is one row's edits, cells by column.
#[derive(Clone, Debug, Default)]
pub(crate) struct RowEdit<'a> {
    pub(crate) num: i64,
    pub(crate) cells: Vec<ColEdit<'a>>,
    pub(crate) attrs: Vec<AttrEdit>,
}

#[derive(Clone, Debug)]
pub(crate) struct ColEdit<'a> {
    pub(crate) col: i64,
    pub(crate) p: Cow<'a, PendingCell>,
}

impl Sheet {
    /// patchRows writes the cell and row edits, row by row in ascending
    /// order. The overlay's keys are sorted once (8 bytes a cell) and each
    /// row's edits gathered into one reused buffer: no second copy of the
    /// overlay is built. consume deletes each cell edit from the overlay as
    /// its row is gathered (buildPatch's final).
    pub(crate) fn patch_rows(&self, p: &ooxml_splice::Patch, consume: bool) -> gostd::Result<()> {
        if self.cells.borrow().is_empty() && self.rows.borrow().is_empty() {
            return Ok(());
        }
        // The overlay is ordered by row and column, so it is only walked. It is
        // taken out meanwhile: nothing below reads the cells through self.
        let cells = self.cells.take();
        if consume {
            return self.patch_rows_of(p, &mut cells.into_iter().map(|(k, c)| (k, Cow::Owned(c))));
        }
        let done = self.patch_rows_of(p, &mut cells.iter().map(|(k, c)| (*k, Cow::Borrowed(c))));
        self.cells.replace(cells);
        done
    }

    /// patch_rows_of is patch_rows for the overlay's cells, in row and
    /// column order: the merge of their rows and the attribute edits' rows.
    fn patch_rows_of<'a>(
        &self,
        p: &ooxml_splice::Patch,
        cells: &mut dyn Iterator<Item = (CellKey, Cow<'a, PendingCell>)>,
    ) -> gostd::Result<()> {
        let lay = self.layout();
        let ix = self.base_index();
        // With an empty sheetData the rows gather in b; otherwise tail is
        // where rows after the last indexed one go: the end of that row,
        // found once.
        let mut b = String::new();
        let mut tail = lay.sd_inner_end;
        if lay.sd_empty {
            b = format!("<{}sheetData>", lay.prefix);
        } else if ix.rows() > 0 {
            tail = locate_row(&self.base_text(), &ix, ix.rows() - 1)
                .map_err(|e| self.unreadable(&e))?
                .end;
        }
        let nums: Vec<i64> = self.rows.borrow().keys().copied().collect();
        let mut nums = nums.into_iter().peekable();
        let mut cells = cells.peekable();
        let mut r = RowEdit::default();
        loop {
            let next = cells.peek().map(|(k, _)| i64::from(k.row));
            r.num = match (next, nums.peek().copied()) {
                (None, None) => break,
                (Some(n), None) | (None, Some(n)) => n,
                (Some(a), Some(b)) => a.min(b),
            };
            r.cells.clear();
            r.attrs.clear();
            while let Some((k, p)) = cells.next_if(|(k, _)| i64::from(k.row) == r.num) {
                r.cells.push(ColEdit {
                    col: i64::from(k.col),
                    p,
                });
            }
            if nums.next_if_eq(&r.num).is_some() {
                r.attrs = self.rows.borrow().get(&r.num).cloned().unwrap_or_default();
            }
            if lay.sd_empty {
                b += &self.new_row(&r)?;
                continue;
            }
            let (i, found) = find_row(&ix, r.num);
            if found {
                self.hold_places(&*self.locate(r.num)?, &mut r.cells);
                self.patch_row(p, &r)?;
                continue;
            }
            let x = self.new_row(&r)?;
            if !x.is_empty() {
                let at = if i < ix.rows() { ix.row(i).2 } else { tail };
                p.replace(at, at, x)?;
            }
        }
        if lay.sd_empty {
            b += &format!("</{}sheetData>", lay.prefix);
            let c = &lay.children[lay.sd as usize];
            p.replace(c.start, c.end, b)?;
        }
        Ok(())
    }

    /// newRow renders a row the base does not hold: its r, its attribute
    /// edits and its new cells; "" when it would hold nothing (only
    /// deletions).
    pub(crate) fn new_row(&self, r: &RowEdit) -> gostd::Result<String> {
        // A deletion's xml is "": it writes nothing.
        let cells: String = r.cells.iter().map(|c| &*c.p.xml).collect();
        let attrs = apply_attr_edits(&[], &r.attrs);
        if cells.is_empty() && attrs.is_empty() {
            return Ok(String::new());
        }
        let mut all = vec![AttrEdit {
            name: "r".to_string(),
            value: r.num.to_string(),
            remove: false,
        }];
        all.extend(attrs);
        self.row_element(&all, &cells)
    }

    /// rowElement renders <row attrs>content</row> (empty when content is "").
    pub(crate) fn row_element(&self, attrs: &[AttrEdit], content: &str) -> gostd::Result<String> {
        let lay = self.layout();
        let mut w = ooxml_splice::Writer::default();
        w.start(&format!("{}row", lay.prefix));
        for a in attrs {
            w.attr(&a.name, &a.value);
        }
        w.end();
        let x = w.string()?;
        if content.is_empty() {
            return Ok(x);
        }
        let mut x = open_tag(x);
        x.reserve(content.len() + lay.prefix.len() + "</row>".len());
        x += content;
        x += "</";
        x += &lay.prefix;
        x += "row>";
        Ok(x)
    }

    /// patchRow writes the edits of the i-th indexed row: per-cell splices
    /// when its start tag stays, else the whole row rebuilt around its
    /// original cells (and the text and other children between them, kept as
    /// they are).
    pub(crate) fn patch_row(&self, p: &ooxml_splice::Patch, r: &RowEdit) -> gostd::Result<()> {
        let rc = self.locate(r.num)?;
        let rs = rc.span;
        let adds = r.cells.iter().any(|c| !c.p.del);
        if r.attrs.is_empty() && !(rs.empty && adds) {
            return self.splice_cells(p, &rc, &r.cells);
        }
        if rc.split() {
            return Err(self.split_row(r.num));
        }
        let attrs = self.row_attrs(r.num)?.unwrap_or_default();
        let base = self.base_text();
        let mut b = String::new();
        let mut at = rs.inner_start;
        // A deletion's xml is "": it writes nothing.
        let mut edits = r.cells.iter().peekable();
        for oc in &rc.cells {
            while let Some(e) = edits.next_if(|e| e.col < oc.col) {
                b += &e.p.xml;
            }
            b += slice(&base, at, oc.start);
            match edits.next_if(|e| e.col == oc.col) {
                Some(e) => b += &e.p.xml,
                None => b += slice(&base, oc.start, oc.end),
            }
            at = oc.end;
        }
        b += slice(&base, at, rc.other);
        for e in edits {
            b += &e.p.xml;
        }
        b += slice(&base, rc.other, rs.inner);
        let x = self.row_element(&attrs, &b)?; // an empty row stays an empty-element tag
        p.replace(rs.start, rs.end, x)
    }

    /// spliceCells replaces, deletes or inserts the edited cells of one row
    /// in place: a new cell goes just before the first cell after it, or
    /// before the row's first non-cell child (or its end tag). A row with
    /// more than one edit is one replacement, from the first edit to the end
    /// of the last, the bytes between edits copied as they are: the output
    /// is the same, and the patch (and the integrity check of it) holds one
    /// span a row rather than one a cell (range.format over whole columns
    /// edits every cell of every row).
    pub(crate) fn splice_cells(
        &self,
        p: &ooxml_splice::Patch,
        rc: &RowCache,
        edits: &[ColEdit],
    ) -> gostd::Result<()> {
        let (cells, other) = (&rc.cells, rc.other);
        // Every edit's span and replacement, in order.
        let mut spans: Vec<(i64, i64, &str)> = Vec::with_capacity(edits.len());
        let mut j = 0;
        for e in edits {
            while j < cells.len() && cells[j].col < e.col {
                j += 1;
            }
            match cells.get(j) {
                // A deletion's xml is "".
                Some(c) if c.col == e.col => spans.push((c.start, c.end, &e.p.xml)),
                _ if e.p.del => {}
                c => {
                    let at = c.map_or(other, |c| c.start);
                    spans.push((at, at, &e.p.xml));
                }
            }
        }
        let (lo, hi) = match spans[..] {
            [] => return Ok(()),
            [(start, end, repl)] => return p.replace(start, end, repl.to_string()),
            [first, .., last] => (first.0, last.1),
        };
        if !spans.is_sorted_by(|a, b| a.1 <= b.0) {
            return Err(self.split_row(rc.num));
        }
        let base = self.base_text();
        let added: usize = spans.iter().map(|s| s.2.len()).sum();
        let gone: i64 = spans.iter().map(|s| s.1 - s.0).sum();
        let mut b = String::with_capacity((hi - lo - gone).max(0) as usize + added);
        let mut at = lo;
        for (start, end, repl) in spans {
            b += slice(&base, at, start);
            b += repl;
            at = end;
        }
        p.replace(lo, hi, b)
    }
}

/// Piece is one run of the worksheet root's content: a top-level element
/// (Local its local name, XML its bytes) or the bytes between two
/// (Local "": whitespace, comments).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub local: String,
    pub xml: Text,
}

impl Sheet {
    /// Pieces returns the root's content split into its top-level elements
    /// and the bytes between them, in order: concatenated, they are the
    /// content exactly. Pending edits are flushed into the base first (Text,
    /// SetText). A structural op rewrites the pieces and gives them back with
    /// SetPieces.
    pub fn pieces(&self) -> gostd::Result<Vec<Piece>> {
        if self.pending() {
            self.set_text(self.text()?)?;
        }
        let lay = self.layout();
        let base = self.base_text();
        let piece = |local: &str, start, end| Piece {
            local: local.to_string(),
            xml: base.slice(start, end),
        };
        let mut out = Vec::with_capacity(2 * lay.children.len() + 1);
        let mut at = lay.content_start;
        for c in &lay.children {
            if c.start > at {
                out.push(piece("", at, c.start));
            }
            out.push(piece(&c.local, c.start, c.end));
            at = c.end;
        }
        if lay.content_end > at {
            out.push(piece("", at, lay.content_end));
        }
        Ok(out)
    }

    /// SetPieces makes the root's content the concatenation of pieces (a
    /// rewrite of Pieces) and gives the sheet that text (SetText): the
    /// prolog and the root's tags stay the base's.
    pub fn set_pieces(&self, pieces: Vec<Piece>) -> gostd::Result<()> {
        let lay = self.layout();
        let base = self.base_text();
        let head = slice(&base, 0, lay.content_start);
        let tail = slice(&base, lay.content_end, base.len() as i64);
        let size: usize = pieces.iter().map(|p| p.xml.len()).sum();
        let mut b = String::with_capacity(head.len() + size + tail.len());
        b += head;
        for p in pieces {
            b += &p.xml;
        }
        b += tail;
        self.set_text(b)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// open_book opens a workbook of one sheet S whose root's content is
    /// content, with the given calcPr and calculation chain ("" for none).
    pub(crate) fn open_book(
        prefix: &str,
        content: &str,
        calc_pr: &str,
        chain: &str,
    ) -> Rc<Workspace> {
        const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        const PKG: &str = "http://schemas.openxmlformats.org/package/2006";
        let ns = xlsx_sml::NS_MAIN;
        let member = |name: &str, body: String| opc::ZipMember {
            name: name.to_string(),
            body,
        };
        let over =
            |part: &str, ct: &str| format!(r#"<Override PartName="{part}" ContentType="{ct}"/>"#);
        let rel = |id: &str, typ: &str, target: &str| {
            format!(r#"<Relationship Id="{id}" Type="{typ}" Target="{target}"/>"#)
        };
        let rels = |body: String| {
            format!(r#"<Relationships xmlns="{PKG}/relationships">{body}</Relationships>"#)
        };
        let mut types = over(
            "/xl/workbook.xml",
            ooxml_ctypes::CT_SPREADSHEETML_SHEET_MAIN,
        ) + &over(
            "/xl/worksheets/sheet1.xml",
            ooxml_ctypes::CT_SPREADSHEETML_WORKSHEET,
        );
        let mut book_rels = rel("rId1", ooxml_ctypes::REL_WORKSHEET, "worksheets/sheet1.xml");
        let mut members = Vec::new();
        if !chain.is_empty() {
            types += &over(
                "/xl/calcChain.xml",
                ooxml_ctypes::CT_SPREADSHEETML_CALC_CHAIN,
            );
            book_rels += &rel("rIdCalc", ooxml_ctypes::REL_CALC_CHAIN, "calcChain.xml");
            members.push(member(
                "xl/calcChain.xml",
                format!(r#"<calcChain xmlns="{ns}">{chain}</calcChain>"#),
            ));
        }
        let (p, decl) = if prefix.is_empty() {
            (String::new(), "xmlns".to_string())
        } else {
            (format!("{prefix}:"), format!("xmlns:{prefix}"))
        };
        let mut all = vec![
            member(
                "[Content_Types].xml",
                format!(
                    r#"<Types xmlns="{PKG}/content-types"><Default Extension="rels" ContentType="{}"/><Default Extension="xml" ContentType="application/xml"/>{types}</Types>"#,
                    ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS
                ),
            ),
            member(
                "_rels/.rels",
                rels(rel(
                    "rId1",
                    ooxml_ctypes::REL_OFFICE_DOCUMENT,
                    "xl/workbook.xml",
                )),
            ),
            member(
                "xl/workbook.xml",
                format!(
                    r#"<workbook xmlns="{ns}" xmlns:r="{REL}"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets>{calc_pr}</workbook>"#
                ),
            ),
            member("xl/_rels/workbook.xml.rels", rels(book_rels)),
            member(
                "xl/worksheets/sheet1.xml",
                format!(r#"<{p}worksheet {decl}="{ns}" xmlns:r="{REL}">{content}</{p}worksheet>"#),
            ),
        ];
        all.append(&mut members);
        let pkg = opc::open_bytes(&opc::build_zip(&all).unwrap(), opc::default_limits()).unwrap();
        new(&pkg).unwrap()
    }

    fn open(content: &str) -> Rc<Sheet> {
        open_book("", content, "", "").sheet("s").unwrap()
    }

    fn rows(rows: &str) -> Rc<Sheet> {
        open(&format!(
            r#"<dimension ref="A1:C3"/><sheetData>{rows}</sheetData>"#
        ))
    }

    /// flushed flushes s and returns its patched part, checking the patch.
    fn flushed(s: &Sheet) -> String {
        s.flush().unwrap();
        match s.part.patch() {
            None => s.base_text().to_string(),
            Some(p) => {
                p.check().unwrap();
                p.string()
            }
        }
    }

    fn sheet_data(text: &str) -> &str {
        let end = "</sheetData>";
        &text[text.find("<sheetData").unwrap()..text.find(end).unwrap() + end.len()]
    }

    const ROW1: &str = r#"<row r="1"><c r="A1"><v>1</v></c><c r="C1"><v>3</v></c></row>"#;
    const ROW3: &str = r#"<row r="3" ht="20" customHeight="1"><c r="B3" s="0"><v>5</v></c></row>"#;

    fn three_rows() -> Rc<Sheet> {
        rows(&format!("{ROW1}<!-- between -->{ROW3}"))
    }

    fn attr(name: &str, value: &str) -> AttrEdit {
        AttrEdit {
            name: name.to_string(),
            value: value.to_string(),
            remove: false,
        }
    }

    #[test]
    fn overlay_cells() {
        type Edit = fn(&Sheet) -> gostd::Result<()>;
        let cases: [(&str, Edit, String); 8] = [
            (
                "replace",
                |s| s.set_cell(1, 1, r#"<c r="A1"><v>9</v></c>"#),
                format!("{}<!-- between -->{ROW3}", ROW1.replace("<v>1<", "<v>9<")),
            ),
            (
                "insert middle",
                |s| s.set_cell(1, 2, r#"<c r="B1"><v>2</v></c>"#),
                format!(
                    "{}<!-- between -->{ROW3}",
                    ROW1.replace(r#"<c r="C1">"#, r#"<c r="B1"><v>2</v></c><c r="C1">"#)
                ),
            ),
            (
                "insert end",
                |s| s.set_cell(1, 5, r#"<c r="E1"><v>2</v></c>"#),
                format!(
                    "{}<!-- between -->{ROW3}",
                    ROW1.replace("</row>", r#"<c r="E1"><v>2</v></c></row>"#)
                ),
            ),
            (
                "new row between",
                |s| s.set_cell(2, 1, r#"<c r="A2"><v>2</v></c>"#),
                format!(r#"{ROW1}<!-- between --><row r="2"><c r="A2"><v>2</v></c></row>{ROW3}"#),
            ),
            (
                "new row after",
                |s| s.set_cell(9, 1, r#"<c r="A9"><v>2</v></c>"#),
                format!(r#"{ROW1}<!-- between -->{ROW3}<row r="9"><c r="A9"><v>2</v></c></row>"#),
            ),
            (
                "delete",
                |s| s.set_cell(1, 3, ""),
                format!(r#"<row r="1"><c r="A1"><v>1</v></c></row><!-- between -->{ROW3}"#),
            ),
            (
                "row attrs",
                |s| {
                    s.set_row_attrs(3, &[attr("ht", "30"), attr("hidden", "1")])?;
                    s.set_cell(3, 1, r#"<c r="A3"><v>4</v></c>"#)
                },
                format!(
                    r#"{ROW1}<!-- between --><row r="3" ht="30" customHeight="1" hidden="1"><c r="A3"><v>4</v></c><c r="B3" s="0"><v>5</v></c></row>"#
                ),
            ),
            (
                "new row with attrs",
                |s| {
                    s.set_cell(2, 2, r#"<c r="B2"><v>2</v></c>"#)?;
                    s.set_row_attrs(2, &[attr("ht", "5")])
                },
                format!(
                    r#"{ROW1}<!-- between --><row r="2" ht="5"><c r="B2"><v>2</v></c></row>{ROW3}"#
                ),
            ),
        ];
        for (name, edit, want) in cases {
            let s = three_rows();
            edit(&s).unwrap();
            assert_eq!(
                sheet_data(&flushed(&s)),
                format!("<sheetData>{want}</sheetData>"),
                "{name}"
            );
        }
    }

    #[test]
    fn overlay_empty_sheet_data() {
        for data in ["<sheetData/>", "<sheetData></sheetData>"] {
            let s = open(data);
            s.set_cell(2, 2, r#"<c r="B2"><v>1</v></c>"#).unwrap();
            s.set_cell(1, 1, r#"<c r="A1"><v>1</v></c>"#).unwrap();
            let want = r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="B2"><v>1</v></c></row></sheetData>"#;
            assert_eq!(sheet_data(&flushed(&s)), want);
        }
    }

    #[test]
    fn overlay_prefixed() {
        let content = r#"<x:dimension ref="A1"/><x:sheetData><x:row r="1"><x:c r="A1"><x:v>1</x:v></x:c></x:row><x:row r="4"/></x:sheetData>"#;
        let s = open_book("x", content, "", "").sheet("S").unwrap();
        assert_eq!(s.prefix(), "x:");
        s.set_cell(4, 2, r#"<x:c r="B4"><x:v>2</x:v></x:c>"#)
            .unwrap();
        assert!(s.set_cell(1, 1, r#"<c r="A1"><v>1</v></c>"#).is_err());
        let got = flushed(&s);
        assert!(
            got.contains(r#"<x:row r="4"><x:c r="B4"><x:v>2</x:v></x:c></x:row>"#),
            "{got}"
        );
        assert!(got.contains(r#"<x:dimension ref="A1:B4"/>"#), "{got}");
    }

    #[test]
    fn overlay_reads() {
        let s = three_rows();
        let c = s.cell(1, 3).unwrap();
        assert_eq!(
            (c.exists, &*c.raw.v, &*c.xml),
            (true, "3", r#"<c r="C1"><v>3</v></c>"#)
        );
        s.set_cell(1, 3, "").unwrap();
        s.set_cell(2, 2, r#"<c r="B2" t="inlineStr"><is><t>x</t></is></c>"#)
            .unwrap();
        assert!(!s.cell(1, 3).unwrap().exists);
        let mut seen = Vec::new();
        s.each(1, 1, 3, 3, &mut |c| {
            seen.push(format!("{}{}", c.raw.v, c.raw.is));
            Ok(())
        })
        .unwrap();
        assert_eq!(seen, ["1", "x", "5"]);
        assert!(s.w.recalc_requested());
    }

    /// A row's edits are one span, the bytes between them kept.
    #[test]
    fn overlay_row_one_span() {
        let s = rows(
            r#"<row r="1"><c r="A1"><v>1</v></c> <c r="C1"><v>3</v></c><!-- x --><c r="E1"><v>5</v></c></row>"#,
        );
        for (col, xml) in [
            (2, r#"<c r="B1"><v>2</v></c>"#),
            (3, ""),
            (5, r#"<c r="E1"><v>9</v></c>"#),
            (6, r#"<c r="F1" s="0"><v>6</v></c>"#),
        ] {
            s.set_cell(1, col, xml).unwrap();
        }
        let start = s.base_text().find("<sheetData").unwrap() as i64;
        let want = r#"<sheetData><row r="1"><c r="A1"><v>1</v></c> <c r="B1"><v>2</v></c><!-- x --><c r="E1"><v>9</v></c><c r="F1" s="0"><v>6</v></c></row></sheetData>"#;
        assert_eq!(sheet_data(&flushed(&s)), want);
        assert_eq!(
            s.part
                .patch()
                .unwrap()
                .spans()
                .iter()
                .filter(|p| p.start >= start)
                .count(),
            1
        );
    }

    #[test]
    fn overlay_formula_and_cache() {
        let s = rows(
            r#"<row r="1"><c r="A1" s="1"><f t="shared" ref="A1:A2" si="0" ca="1">B1+1</f><v>3</v></c><c r="B1"><v>1</v></c></row>"#,
        );
        let xml = |s: &Sheet| s.cell(1, 1).unwrap().xml;
        s.set_formula_text(1, 1, "Other!B1").unwrap();
        assert_eq!(
            xml(&s),
            r#"<c r="A1" s="1"><f t="shared" ref="A1:A2" si="0" ca="1">Other!B1</f><v>3</v></c>"#
        );
        s.set_formula(
            1,
            1,
            Some(&Formula {
                text: "B1+2".to_string(),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(xml(&s), r#"<c r="A1" s="1"><f ca="1">B1+2</f><v>3</v></c>"#);
        s.set_cached_value(1, 1, "str", "a<b").unwrap();
        assert_eq!(
            xml(&s),
            r#"<c r="A1" s="1" t="str"><f ca="1">B1+2</f><v>a&lt;b</v></c>"#
        );
        s.clear_cell(1, 1).unwrap();
        assert_eq!(xml(&s), r#"<c r="A1" s="1"/>"#);
        assert!(s.set_cached_value(1, 1, "", "1").is_err());
        assert!(s.set_formula_text(1, 2, "1").is_err());
    }

    #[test]
    fn overlay_styles() {
        let s = open(&format!(
            r#"<cols><col min="2" max="4" style="7" width="9"/></cols><sheetData>{ROW1}{ROW3}</sheetData>"#
        ));
        assert_eq!(s.default_style(1, 3).unwrap(), 7);
        s.set_row_attrs(1, &[attr("s", "4"), attr("customFormat", "1")])
            .unwrap();
        assert_eq!(s.default_style(1, 3).unwrap(), 4);
        s.set_cell_style(3, 2, 2).unwrap();
        s.set_cell_style(2, 1, 3).unwrap();
        let got = flushed(&s);
        assert!(got.contains(r#"<c r="B3" s="2"><v>5</v></c>"#), "{got}");
        assert!(
            got.contains(r#"<row r="2"><c r="A2" s="3"/></row>"#),
            "{got}"
        );
    }

    #[test]
    fn overlay_set_text() {
        let s = three_rows();
        s.set_cell(1, 1, r#"<c r="A1"><v>7</v></c>"#).unwrap();
        let text = s.text().unwrap();
        assert!(
            std::ptr::eq(&*text, &*s.text().unwrap()),
            "the text is built once per state"
        );
        let text = text
            .replace(r#"<row r="3""#, r#"<row r="4""#)
            .replace(r#"r="B3""#, r#"r="B4""#);
        s.set_text(text.clone()).unwrap();
        assert!(
            s.set_text(text.replace(r#"<row r="4""#, r#"<row r="0""#))
                .is_err()
        );
        s.set_cell(4, 3, r#"<c r="C4"><v>8</v></c>"#).unwrap();
        let want = r#"<sheetData><row r="1"><c r="A1"><v>7</v></c><c r="C1"><v>3</v></c></row><!-- between --><row r="4" ht="20" customHeight="1"><c r="B4" s="0"><v>5</v></c><c r="C4"><v>8</v></c></row></sheetData>"#;
        assert_eq!(sheet_data(&flushed(&s)), want);
        assert_eq!(s.part.patch().unwrap().spans().len(), 1);
    }

    #[test]
    fn overlay_elements_and_pieces() {
        let s = open(&format!(
            r#"<sheetFormatPr defaultRowHeight="15"/><sheetData>{ROW1}</sheetData><mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#
        ));
        s.set_element("cols", r#"<cols><col min="1" max="1" width="20"/></cols>"#)
            .unwrap();
        assert!(s.set_element("cols", "<cols><col").is_err());
        let mut pieces = s.pieces().unwrap();
        let locals: Vec<&str> = pieces.iter().map(|p| &*p.local).collect();
        assert_eq!(locals, ["sheetFormatPr", "cols", "sheetData", "mergeCells"]);
        pieces[3].xml = "".into();
        s.set_pieces(pieces).unwrap();
        let got = flushed(&s);
        assert!(
            !got.contains("mergeCells") && got.contains("</cols><sheetData>"),
            "{got}"
        );
    }

    /// Dimension growth is computed at each flush.
    #[test]
    fn grow_after_flush() {
        let s = three_rows();
        s.set_cell(4, 4, r#"<c r="D4"><v>1</v></c>"#).unwrap();
        s.w.flush().unwrap();
        s.set_cell(9, 6, r#"<c r="F9"><v>1</v></c>"#).unwrap();
        assert!(flushed(&s).contains(r#"<dimension ref="A1:F9"/>"#));
    }

    /// A cell set and set back leaves no edit.
    #[test]
    fn restored_cell_is_no_edit() {
        let s = three_rows();
        s.set_cell(1, 1, r#"<c r="A1"><v>9</v></c>"#).unwrap();
        s.set_cell(1, 1, r#"<c r='A1'><v>1</v></c>"#).unwrap();
        s.set_cell(8, 8, r#"<c r="H8"><v>9</v></c>"#).unwrap();
        s.set_cell(8, 8, "").unwrap();
        assert!(!s.dirty());
    }

    /// A row with a stray element between its cells takes the edits that
    /// have a place, and refuses the others at the operation that made them.
    #[test]
    fn a_split_row_refuses_what_has_no_place() {
        let split = || {
            rows(r#"<row r="1"><c r="A1"/></row><row r="2"><c r="A2"/><v>1</v><c r="G2"/></row>"#)
        };
        let (g, h) = (r#"<c r="G2"><v>7</v></c>"#, r#"<c r="H2"><v>8</v></c>"#);
        let refused = |s: &Sheet| {
            let err = s.w.flush().unwrap_err();
            let detail = err.with_as(|u: &Unreadable| u.detail.clone());
            assert_eq!(
                detail.as_deref(),
                Some("row 2: a cell follows content that is not a cell")
            );
            s.w.at_fault()
        };

        let s = split();
        s.set_cell(2, 7, g).unwrap();
        s.set_cell(2, 1, r#"<c r="A2"><v>6</v></c>"#).unwrap();
        assert_eq!(
            sheet_data(&flushed(&s)),
            r#"<sheetData><row r="1"><c r="A1"/></row><row r="2"><c r="A2"><v>6</v></c><v>1</v><c r="G2"><v>7</v></c></row></sheetData>"#
        );

        let s = split();
        s.set_cell(1, 1, r#"<c r="A1"><v>1</v></c>"#).unwrap();
        s.w.set_op(3);
        s.set_cell(2, 7, g).unwrap();
        s.w.set_op(4);
        s.set_cell(2, 8, h).unwrap();
        assert_eq!(refused(&s), Some(3));

        // An edit taken back leaves nothing to refuse.
        let s = split();
        s.set_cell(2, 7, g).unwrap();
        s.set_cell(2, 8, h).unwrap();
        s.set_cell(2, 8, "").unwrap();
        assert!(flushed(&s).contains(g));

        let s = split();
        s.w.set_op(2);
        s.row_attrs(2).unwrap();
        s.set_row_attrs(2, &[attr("ht", "30")]).unwrap();
        assert_eq!(refused(&s), Some(2));
    }

    #[test]
    fn refusals() {
        for data in [
            r#"<row r="2"/><row r="1"/>"#,
            r#"<row r="1"><c r="B1"/><c r="A1"/></row>"#,
            r#"<row r="1"><c r="A2"/></row>"#,
        ] {
            let w = open_book("", &format!("<sheetData>{data}</sheetData>"), "", "");
            assert!(
                w.sheet("S")
                    .is_err_and(|e| e.find::<Unreadable>().is_some()),
                "{data}"
            );
        }
        let s = three_rows();
        assert!(s.w.sheet("Nope").is_err_and(|e| e.is(&err_not_found())));
        for xml in [
            r#"<c r="B1"><v>1</v></c>"#,
            r#"<c r="A1"><v>1</v>"#,
            r#"<c r="A1"/><c r="A1"/>"#,
            "<v>1</v>",
        ] {
            assert!(s.set_cell(1, 1, xml).is_err(), "{xml}");
        }
        assert!(!s.dirty());
    }

    #[test]
    fn attr_edits_apply_in_order() {
        let was = [attr("r", "1"), attr("ht", "5")];
        let gone = AttrEdit {
            remove: true,
            ..attr("ht", "")
        };
        let got = apply_attr_edits(
            &was,
            &[
                gone.clone(),
                attr("s", "1"),
                attr("ht", "7"),
                attr("s", "2"),
            ],
        );
        assert_eq!(got, [attr("r", "1"), attr("s", "2"), attr("ht", "7")]);
        assert_eq!(apply_attr_edits(&[], &[gone]), []);
    }
}
