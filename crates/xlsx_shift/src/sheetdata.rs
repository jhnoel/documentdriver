use crate::*;
use gostd::fmt::q;
use gostd::strconv::atoi;
use gostd::strings::{count, trim_space};
use gostd::{Error, Result, bail, errorf};
use ooxml_xmlscan::{
    Attr, Kind, Token, attrs, decode_text, element_end, find_attr, is_space, next,
};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::rc::Rc;
use xlsx_edit::{Held, HeldCell, HeldRow};
use xlsx_formula::{
    Edit, EditKind, FormulaCell, MAX_COLS, MAX_ROWS, Sheets, parse_cell, parse_range, shift,
};

/// Stats is what one rewrite did.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stats {
    /// Adjusted counts the formulas whose text changed.
    pub adjusted: Cell<i64>,
    /// RefErrors are the cells (A1 form, no sheet) or names whose
    /// formula gained a #REF! it did not have.
    pub ref_errors: RefCell<Vec<String>>,
}

/// SheetData rewrites xml, the edited sheet's whole <sheetData> element
/// as Sheet.Pieces gives it (prefix as in the sheet), for e on that same
/// sheet (sh.Own is e.Sheet), in one streaming pass (chunk K7a): no tree.
///
///   - Rows at or after the point move by Count (r rewritten), rows a
///     delete removes go; every cell's r follows its row (row edits) or
///     its column (column edits); cells a column delete removes go. Every
///     other byte of a row and a cell (attributes, values, inline
///     strings, unknown children) is kept as it is. A row or cell with
///     no r has the position its order gives it; one that moves gains
///     an explicit r, one that does not move stays implicit. An r
///     added here (single-quoted, see insertR) is dropped again when
///     a later edit puts the row or cell back at its order position,
///     so insert then inverse delete restores the input.
///   - Every <f> text is rewritten with formula.Shift(text, sh, e) (a
///     reference to the sheet from its own cells is unqualified).
///   - Shared groups (t="shared"): collected in a first pass (masters
///     and members by si, in document order: an si reused later starts a
///     new group) and handed to PlanShared (shared.go, chunk K7b), whose
///     per-cell answer this pass writes; nextSI is the sheet's largest si
///     plus one.
///   - Array formulas and data tables (t="array", t="dataTable"): moved
///     whole (ref shifted) when the edit is entirely before or after
///     them; refused (*Refused) when it cuts them, their first cell
///     included, or deletes a data table's input cell; a delete that
///     removes one whole removes it.
///   - A cell holding a value or a formula left past the grid by an
///     insert is refused (*Refused); formatting alone pushed past it (a
///     row with only attributes or style-only cells, a cell with only a
///     style) goes (ruling C7).
///   - row@spans is left as it is (E12: a stale spans loses nothing).
///
/// Stats.Adjusted counts the <f> texts that changed (shared children
/// without text are not counted); RefErrors the cells whose formula
/// gained #REF!. The output is well formed (each piece is built with
/// splice.Writer or copied); the caller re-indexes it (SetPieces).
pub fn sheet_data(xml: &str, sh: &Sheets, e: &Edit) -> Result<(String, Stats)> {
    let (out, stats, _) = sheet_data_(xml, sh, e, false, 0)?;
    Ok((out, stats))
}

/// sheetDataHeld is SheetData that returns the formatting an insert
/// pushes past the grid (whole rows and cells, each with the text before
/// it, at their positions after e) instead of dropping it, to be held
/// for the rest of the plan (ruling B52). It is NoRoom when the shared
/// formulas it takes apart need more than room bytes (check_room).
pub(crate) fn sheet_data_held(
    xml: &str,
    sh: &Sheets,
    e: &Edit,
    room: i64,
) -> Result<(String, Stats, Rc<Held>)> {
    let (out, stats, held) = sheet_data_(xml, sh, e, true, room)?;
    Ok((out, stats, Rc::new(held.unwrap_or_default())))
}

/// sheetData is SheetData, and with hold sheetDataHeld.
pub(crate) fn sheet_data_(
    xml: &str,
    sh: &Sheets,
    e: &Edit,
    hold: bool,
    room: i64,
) -> Result<(String, Stats, Option<Held>)> {
    shift("", sh, e)?;
    let (groups, next_si) = sd_shared_groups(xml)?;
    check_room(&groups, sh, e, room)?;
    let (plan, stats) = if groups.is_empty() {
        Default::default()
    } else {
        plan_shared(&groups, next_si, sh, e)?
    };
    let mut w = SdW {
        xml,
        b: String::with_capacity(xml.len() + xml.len() / 16 + 64),
        at: 0,
        stack: Vec::new(),
        sh,
        e,
        plan,
        stats,
        is_row: matches!(e.kind, EditKind::InsertRows | EditKind::DeleteRows),
        last_row: 0,
        row: 0,
        last_col: 0,
        last_out_row: 0,
        out_row: 0,
        last_out_col: 0,
        cell_r: 0,
        cell_c: 0,
        in_r: 0,
        in_c: 0,
        held: hold.then(Held::default),
    };
    w.run()?;
    w.stats.ref_errors.borrow_mut().sort_by_cached_key(|c| {
        let c = parse_cell(c).unwrap_or_default();
        (c.row, c.col)
    });
    Ok((w.b, w.stats, w.held))
}

/// sdSharedGroups collects the shared-formula groups of xml (pre-edit
/// positions, document order) in one light scan: it keeps only the
/// groups, never the sheet.
pub(crate) fn sd_shared_groups(xml: &str) -> Result<(Vec<SharedGroup>, i64)> {
    let mut groups: Vec<SharedGroup> = Vec::new();
    let mut si_idx = HashMap::new();
    let mut max_si = -1;
    let mut stack: Vec<SdFr> = Vec::new();
    let (mut last_row, mut row, mut last_col) = (0, 0, 0);
    let mut cell = FormulaCell::default();
    let (mut root_seen, mut root_closed) = (false, false);
    let mut pos = 0;
    while pos < xml.len() as i64 {
        let t = next(xml, pos)?;
        pos = t.end;
        if !t.is_element() && t.kind != Kind::EndTag {
            continue;
        }
        let name = t.local(xml);
        if t.kind == Kind::EndTag {
            match stack.pop() {
                Some(fr) if fr.name == name => root_closed |= fr.kind == SdKind::Root,
                _ => bail!("sheetdata: mismatched closing {name}"),
            }
            continue;
        }
        let empty = t.kind == Kind::EmptyTag;
        let Some(parent) = stack.last() else {
            if name != "sheetData" {
                bail!("sheetdata: unexpected root {name}");
            }
            if root_seen {
                bail!("sheetdata: multiple roots");
            }
            root_seen = true;
            if empty {
                root_closed = true;
            } else {
                stack.push(SdFr {
                    name,
                    kind: SdKind::Root,
                    skip: false,
                });
            }
            continue;
        };
        let kind = match (parent.kind, name) {
            (SdKind::Root, "row") => {
                (row, _) = sd_row_num(xml, t, &mut last_row)?;
                last_col = 0;
                SdKind::Row
            }
            (SdKind::Row, "c") => {
                let (c, _) = sd_cell_pos(xml, t, row, &mut last_col)?;
                cell = FormulaCell {
                    row: c.row,
                    col: c.col,
                    ..Default::default()
                };
                SdKind::Cell
            }
            (SdKind::Cell, "f") => {
                let f = sd_parse_f(xml, t)?;
                if f.typ == "shared" {
                    let Some(si) = f.si else {
                        bail!("sheetdata: shared formula without si");
                    };
                    max_si = max_si.max(si.v);
                    if !f.text.is_empty() {
                        let Some(ref_) = &f.ref_ else {
                            bail!("sheetdata: shared master without ref");
                        };
                        let Some(r) = parse_range(trim_space(&ref_.v)) else {
                            bail!("sheetdata: invalid shared ref {}", q(&ref_.v));
                        };
                        groups.push(SharedGroup {
                            si: si.v,
                            master: cell,
                            text: f.text.into_owned(),
                            ref_: r,
                            members: vec![cell],
                        });
                        si_idx.insert(si.v, groups.len() - 1);
                    } else if let Some(&i) = si_idx.get(&si.v) {
                        groups[i].members.push(cell);
                    }
                }
                pos = f.end;
                continue;
            }
            _ => SdKind::Other,
        };
        if !empty {
            stack.push(SdFr {
                name,
                kind,
                skip: false,
            });
        }
    }
    sd_closed(&stack, root_seen, root_closed)?;
    Ok((
        groups,
        if max_si >= 0 {
            max_si.wrapping_add(1)
        } else {
            0
        },
    ))
}

/// sd_closed fails unless the scan ended with every element closed and one
/// whole sheetData seen.
fn sd_closed(stack: &[SdFr], root_seen: bool, root_closed: bool) -> Result<()> {
    if let Some(fr) = stack.last() {
        bail!("sheetdata: unclosed element {}", fr.name);
    }
    if !root_seen {
        bail!("sheetdata: missing sheetData");
    }
    if !root_closed {
        bail!("sheetdata: unclosed sheetData");
    }
    Ok(())
}

/// sd_span is xml[start..end].
pub(crate) fn sd_span(xml: &str, start: i64, end: i64) -> &str {
    &xml[start as usize..end as usize]
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SdKind {
    Root,
    Row,
    Cell,
    Other,
}

#[derive(Clone, Copy)]
pub(crate) struct SdFr<'a> {
    pub(crate) name: &'a str,
    pub(crate) kind: SdKind,
    pub(crate) skip: bool,
}

/// sdW is the streaming writer: it copies xml into b unchanged except
/// for the spans it rewrites, holding only the current row and cell.
pub(crate) struct SdW<'a> {
    pub(crate) xml: &'a str,
    pub(crate) b: String,
    pub(crate) at: i64,
    pub(crate) stack: Vec<SdFr<'a>>,
    pub(crate) sh: &'a Sheets,
    pub(crate) e: &'a Edit,
    pub(crate) plan: BTreeMap<FormulaCell, SharedCell>,
    pub(crate) stats: Stats,
    pub(crate) is_row: bool,
    pub(crate) last_row: i64,
    pub(crate) row: i64,
    pub(crate) last_col: i64,
    pub(crate) last_out_row: i64,
    pub(crate) out_row: i64,
    pub(crate) last_out_col: i64,
    pub(crate) cell_r: i64,
    pub(crate) cell_c: i64,
    /// inR, inC are the current cell's position before the edit (the
    /// address an Unlexed names).
    pub(crate) in_r: i64,
    pub(crate) in_c: i64,
    /// held, when set, collects the formatting the edit pushes past the
    /// grid instead of dropping it (sheetDataHeld).
    pub(crate) held: Option<Held>,
}

impl<'a> SdW<'a> {
    /// holdOff drops the element starting at t, which the edit pushes past
    /// the grid to row row and column col (formatting alone), together with
    /// the text before it, and keeps both in w.held when it is set; it
    /// returns where scanning goes on.
    pub(crate) fn hold_off(&mut self, t: Token, kind: SdKind, row: i64, col: i64) -> Result<i64> {
        let Some(held) = &self.held else {
            return Ok(self.drop(t, kind));
        };
        let (_, end) = element_end(self.xml, t)?;
        let xml = sd_span(self.xml, self.at, end).to_string();
        if kind == SdKind::Row {
            held.rows.borrow_mut().push(HeldRow { num: row, xml });
        } else {
            held.cells.borrow_mut().push(HeldCell { row, col, xml });
        }
        self.at = end;
        Ok(end)
    }

    /// emitTo copies the input up to pos into the output.
    pub(crate) fn emit_to(&mut self, pos: i64) {
        if pos > self.at {
            self.b.push_str(sd_span(self.xml, self.at, pos));
            self.at = pos;
        }
    }

    /// writeInt writes n in decimal into the output.
    pub(crate) fn write_int(&mut self, n: i64) {
        let _ = write!(self.b, "{n}"); // writing to a String cannot fail
    }

    /// writeCell writes the A1 form of cell (r, c) into b, keeping the
    /// position's $-flags.
    pub(crate) fn write_cell(&mut self, r: i64, c: i64, row_abs: bool, col_abs: bool) {
        if col_abs {
            self.b.push('$');
        }
        xlsx_formula::append_column_name(&mut self.b, c);
        if row_abs {
            self.b.push('$');
        }
        self.write_int(r);
    }

    /// insertR writes an r attribute holding the new position of a row or
    /// cell that had no r (its position was implicit) but moved. The
    /// attribute is inserted just after the tag name; the rest of the tag
    /// is copied unchanged by the caller's emitTo. It is written with
    /// single quotes: that is how a later edit in this package tells an
    /// r it added itself (which an inverse edit may drop again when the
    /// row or cell is back at the position its order gives it) from an
    /// r the sheet already had, which is never dropped.
    pub(crate) fn insert_r(&mut self, t: Token, write: impl FnOnce(&mut Self)) {
        self.emit_to(t.name_end);
        self.b.push_str(" r='");
        write(self);
        self.b.push('\'');
        self.at = t.name_end;
    }

    /// dropAttr removes the r attribute of t (with the space before it):
    /// a row or cell whose r was added by insertR (single-quoted) and
    /// whose new position is the position its order in the output gives
    /// it is written implicit again, so an insert followed by its
    /// inverse delete restores a moved implicit row or cell. Rows and
    /// cells that do not move, and originally explicit ones, keep
    /// their r as it was. a is the r attribute as xmlscan writes it, so
    /// a.Start is the whitespace before its name.
    pub(crate) fn drop_attr(&mut self, a: Attr) {
        self.emit_to(a.start);
        self.at = a.end();
    }

    /// run rewrites the whole sheetData and returns the first error met.
    pub(crate) fn run(&mut self) -> Result<()> {
        let xml = self.xml;
        let (mut root_seen, mut root_closed) = (false, false);
        let mut pos = 0;
        while pos < xml.len() as i64 {
            let t = next(xml, pos)?;
            pos = t.end;
            if !t.is_element() && t.kind != Kind::EndTag {
                continue;
            }
            let name = t.local(xml);
            if t.kind == Kind::EndTag {
                let Some(&fr) = self.stack.last() else {
                    bail!("sheetdata: unexpected closing {name}");
                };
                if fr.name != name {
                    bail!("sheetdata: mismatched closing {name} for {}", fr.name);
                }
                self.stack.pop();
                if !fr.skip {
                    self.emit_to(t.end);
                } else if !self.stack.last().is_some_and(|p| p.skip) {
                    self.at = t.end;
                }
                root_closed |= fr.kind == SdKind::Root;
                continue;
            }
            let empty = t.kind == Kind::EmptyTag;
            let Some(&parent) = self.stack.last() else {
                if name != "sheetData" {
                    bail!("sheetdata: unexpected root {name}");
                }
                if root_seen {
                    bail!("sheetdata: multiple roots");
                }
                root_seen = true;
                self.emit_to(t.end);
                if empty {
                    root_closed = true;
                } else {
                    self.stack.push(SdFr {
                        name,
                        kind: SdKind::Root,
                        skip: false,
                    });
                }
                continue;
            };
            if parent.skip {
                if parent.kind == SdKind::Row && name == "c" {
                    self.deleted_cell(t)?;
                }
                if !empty {
                    self.stack.push(SdFr {
                        name,
                        kind: SdKind::Other,
                        skip: true,
                    });
                }
                continue;
            }
            pos = match (parent.kind, name) {
                (SdKind::Root, "row") => self.row_tag(t)?,
                (SdKind::Row, "c") => self.cell_tag(t)?,
                (SdKind::Cell, "f") => self.formula_tag(t)?,
                _ => {
                    self.emit_to(t.end);
                    if !empty {
                        self.stack.push(SdFr {
                            name,
                            kind: SdKind::Other,
                            skip: false,
                        });
                    }
                    t.end
                }
            };
        }
        sd_closed(&self.stack, root_seen, root_closed)?;
        self.emit_to(xml.len() as i64);
        Ok(())
    }

    /// rowTag handles one row start tag, rewriting or dropping it, and returns its end.
    pub(crate) fn row_tag(&mut self, t: Token) -> Result<i64> {
        let (n, attr) = sd_row_num(self.xml, t, &mut self.last_row)?;
        (self.row, self.last_col) = (n, 0);
        let mut new_row = n;
        if self.is_row {
            match sd_map_coord(n, self.e, MAX_ROWS) {
                Ok(Some(nv)) => new_row = nv,
                Ok(None) => return Ok(self.drop(t, SdKind::Row)),
                Err(err) => {
                    if !sd_format_only_row(self.xml, t) {
                        return Err(err);
                    }
                    // A row pushed past row 1,048,576 that holds only
                    // formatting (its attributes, cells with only a style)
                    // goes, as Excel drops it (ruling C7), or is held
                    // (ruling B52).
                    return self.hold_off(t, SdKind::Row, n + self.e.count, 0);
                }
            }
        }
        let out_imp_row = self.last_out_row + 1;
        (self.last_out_row, self.out_row, self.last_out_col) = (new_row, new_row, 0);
        if new_row != n {
            match attr {
                Some(a) if new_row == out_imp_row && a.quote(self.xml) == b'\'' => {
                    self.drop_attr(a)
                }
                Some(a) => {
                    let (start, end) = sd_trimmed(self.xml, a);
                    self.emit_to(start);
                    self.write_int(new_row);
                    self.at = end;
                }
                None => self.insert_r(t, |w| w.write_int(new_row)),
            }
        }
        self.emit_to(t.end);
        if t.kind != Kind::EmptyTag {
            self.stack.push(SdFr {
                name: t.local(self.xml),
                kind: SdKind::Row,
                skip: false,
            });
        }
        Ok(t.end)
    }
}

/// sdTrimmed returns the span of attribute a's value in xml without its
/// leading and trailing XML whitespace: a rewritten r keeps the spaces
/// around the number as they were, so an insert then its inverse delete
/// restores the attribute's bytes.
pub(crate) fn sd_trimmed(xml: &str, a: Attr) -> (i64, i64) {
    let b = xml.as_bytes();
    let (mut start, mut end) = (a.value_start, a.value_end);
    while start < end && is_space(b[start as usize]) {
        start += 1;
    }
    while end > start && is_space(b[end as usize - 1]) {
        end -= 1;
    }
    (start, end)
}

/// sdFormatOnlyRow reports whether the row starting at t holds only
/// formatting: no child element but cells, and no cell with a child
/// element (a value, a formula, an inline string); false when what
/// follows does not lex.
pub(crate) fn sd_format_only_row(xml: &str, t: Token) -> bool {
    if t.kind == Kind::EmptyTag {
        return true;
    }
    let mut pos = t.end;
    while pos < xml.len() as i64 {
        let Ok(c) = next(xml, pos) else {
            return false;
        };
        if c.kind == Kind::EndTag {
            return true;
        }
        pos = c.end;
        if c.is_element() {
            if c.local(xml) != "c" || !sd_empty_element(xml, c) {
                return false;
            }
            let Ok((_, end)) = element_end(xml, c) else {
                return false;
            };
            pos = end;
        }
    }
    false
}

/// sdEmptyElement reports whether the element starting at t has no
/// child element (self-closing, or only text, comments and processing
/// instructions before its end tag); false when what follows does not lex.
pub(crate) fn sd_empty_element(xml: &str, t: Token) -> bool {
    if t.kind == Kind::EmptyTag {
        return true;
    }
    let mut pos = t.end;
    while pos < xml.len() as i64 {
        let Ok(c) = next(xml, pos) else {
            return false;
        };
        if c.kind == Kind::EndTag {
            return true;
        }
        if c.is_element() {
            return false;
        }
        pos = c.end;
    }
    false
}

impl<'a> SdW<'a> {
    /// cellTag handles one cell tag, refusing a cut array formula, and returns its end.
    pub(crate) fn cell_tag(&mut self, t: Token) -> Result<i64> {
        let (pos, attr) = sd_cell_pos(self.xml, t, self.row, &mut self.last_col)?;
        let (r, c) = (pos.row, pos.col);
        let (mut new_r, mut new_c, mut del) = (r, c, false);
        if self.is_row {
            match sd_map_coord(r, self.e, MAX_ROWS)? {
                Some(nv) => new_r = nv,
                None => del = true,
            }
        } else {
            match sd_map_coord(c, self.e, MAX_COLS) {
                Ok(Some(nv)) => new_c = nv,
                Ok(None) => del = true,
                Err(err) => {
                    if !sd_empty_element(self.xml, t) {
                        return Err(err);
                    }
                    // A cell pushed past column XFD with only a style goes,
                    // as a cols run there does (ruling C7), or is held
                    // (ruling B52).
                    return self.hold_off(t, SdKind::Cell, r, c + self.e.count);
                }
            }
        }
        if !del && t.kind != Kind::EmptyTag {
            match sd_array_cell(self.xml, t, self.e, self.is_row)? {
                SdArray::Kept => {}
                SdArray::Whole => del = true,
                SdArray::Cut { ref_, data_table } => {
                    return Err(self.cut_array(&ref_, data_table));
                }
            }
        } else if del {
            self.deleted_cell(t)?;
        }
        (self.cell_r, self.cell_c) = (new_r, new_c);
        (self.in_r, self.in_c) = (r, c);
        if del {
            return Ok(self.drop(t, SdKind::Cell));
        }
        let out_imp_col = self.last_out_col + 1;
        self.last_out_col = new_c;
        if new_r != r || new_c != c {
            let implicit =
                new_r == self.out_row && new_c == out_imp_col && !pos.row_abs && !pos.col_abs;
            match attr {
                Some(a) if implicit && a.quote(self.xml) == b'\'' => self.drop_attr(a),
                Some(a) => {
                    let (start, end) = sd_trimmed(self.xml, a);
                    self.emit_to(start);
                    self.write_cell(new_r, new_c, pos.row_abs, pos.col_abs);
                    self.at = end;
                }
                None => self.insert_r(t, |w| w.write_cell(new_r, new_c, pos.row_abs, pos.col_abs)),
            }
        }
        self.emit_to(t.end);
        if t.kind != Kind::EmptyTag {
            self.stack.push(SdFr {
                name: t.local(self.xml),
                kind: SdKind::Cell,
                skip: false,
            });
        }
        Ok(t.end)
    }

    /// drop removes the element starting at t (already decided): the text
    /// before it is copied, the element itself is not.
    pub(crate) fn drop(&mut self, t: Token, kind: SdKind) -> i64 {
        self.emit_to(t.start);
        if t.kind == Kind::EmptyTag {
            self.at = t.end;
        } else {
            self.stack.push(SdFr {
                name: t.local(self.xml),
                kind,
                skip: true,
            });
        }
        t.end
    }

    /// formulaTag rewrites one formula element for the edit and returns its end.
    pub(crate) fn formula_tag(&mut self, t: Token) -> Result<i64> {
        let f = sd_parse_f(self.xml, t)?;
        let post = FormulaCell {
            row: self.cell_r,
            col: self.cell_c,
            ..Default::default()
        };
        match &*f.typ {
            "shared" => match self.plan.get(&post).cloned() {
                Some(entry) => self.shared_f(t, &f, &entry)?,
                None => self.emit_to(f.end),
            },
            "array" | "dataTable" => self.array_f(&f, post)?,
            _ if f.empty => self.emit_to(f.end),
            _ => {
                if let Some(ed) = self.shift_text(&f, post)? {
                    self.emit_to(ed.vs);
                    self.b.push_str(&ed.repl);
                    self.at = ed.ve;
                }
                self.emit_to(f.end);
            }
        }
        Ok(f.end)
    }

    /// shift_text shifts the text of f, the formula of the cell now at post,
    /// counts what it did in the stats, and returns the edit when the text
    /// changes.
    fn shift_text(&mut self, f: &SdF, post: FormulaCell) -> Result<Option<SdEdit>> {
        let shifted = match shift(&f.text, self.sh, self.e) {
            Ok(shifted) => shifted,
            Err(err) => return self.unlexed(Some(&err), &f.text).map(|()| None),
        };
        if count(&shifted, "#REF!") > count(&f.text, "#REF!") {
            self.stats.ref_errors.borrow_mut().push(post.string());
        }
        if shifted == f.text {
            return Ok(None);
        }
        self.stats.adjusted.set(self.stats.adjusted.get() + 1);
        Ok(Some(SdEdit {
            vs: f.text_vs,
            ve: f.text_ve,
            repl: sd_escape(&shifted).into_owned(),
        }))
    }

    /// unlexed is the package's unlexed for a formula text of the current
    /// cell (named by its address before the edit).
    pub(crate) fn unlexed(&self, err: Option<&Error>, text: &str) -> Result<()> {
        let cell = FormulaCell {
            row: self.in_r,
            col: self.in_c,
            ..Default::default()
        };
        unlexed(err, &mut cell_formula(&self.sh.own, cell), text)
    }
}

/// cellFormula is the Unlexed of a cell formula of sheet at c.
pub(crate) fn cell_formula(sheet: &str, c: FormulaCell) -> Unlexed {
    Unlexed {
        target: xlsx_model::sheet_id(sheet),
        where_: xlsx_formula::sheet_prefix(sheet, "") + &c.string(),
        text: String::new(),
    }
}

impl<'a> SdW<'a> {
    /// arrayF shifts an array or data-table formula and emits its edits.
    pub(crate) fn array_f(&mut self, f: &SdF, post: FormulaCell) -> Result<()> {
        let mut edits = Vec::new();
        self.shift_ref(f.ref_.as_ref(), &mut edits)?;
        if f.typ == "array" && !f.empty {
            edits.extend(self.shift_text(f, post)?);
        }
        if f.typ == "dataTable" {
            for a in [&f.r1, &f.r2] {
                self.check_input(a.as_ref())?;
                self.shift_ref(a.as_ref(), &mut edits)?;
            }
        }
        self.emit_edits(&mut edits, f.end);
        Ok(())
    }

    /// check_input refuses the edit when it deletes the data table input
    /// cell that attribute a names.
    fn check_input(&self, a: Option<&SdAttr<Cow<str>>>) -> Result<()> {
        let Some(a) = a else {
            return Ok(());
        };
        let orig = trim_space(&a.v);
        let shifted = shift(orig, self.sh, self.e)?;
        if shifted != orig
            && let Some((_, true)) = xlsx_formula::parse_ref_body(&shifted)
        {
            return Err(Error::of(Refused {
                construct: format!("a data table's input cell at {}!{orig}", self.e.sheet),
                ..Refused::default()
            }));
        }
        Ok(())
    }

    /// shift_ref adds the edit of reference attribute a to edits when the
    /// shift changes it.
    fn shift_ref(&self, a: Option<&SdAttr<Cow<str>>>, edits: &mut Vec<SdEdit>) -> Result<()> {
        let Some(a) = a else {
            return Ok(());
        };
        let orig = trim_space(&a.v);
        let shifted = shift(orig, self.sh, self.e)?;
        if shifted != orig {
            edits.push(SdEdit {
                vs: a.vs,
                ve: a.ve,
                repl: shifted,
            });
        }
        Ok(())
    }

    /// sharedF adjusts a shared formula to its planned group entry.
    pub(crate) fn shared_f(&mut self, t: Token, f: &SdF, entry: &SharedCell) -> Result<()> {
        let master = !f.text.is_empty();
        if !entry.shared {
            let text = Some(&*entry.text).filter(|text| !text.is_empty());
            return self.rebuild_f(t, f, &SdDesired::default(), text);
        }
        if entry.master && !master {
            let d = SdDesired {
                t: Some("shared"),
                ref_: Some(&entry.ref_),
                si: Some(entry.si),
            };
            return self.rebuild_f(t, f, &d, Some(&entry.text));
        }
        if !entry.master && master {
            return self.rebuild_f(
                t,
                f,
                &SdDesired {
                    t: Some("shared"),
                    ref_: None,
                    si: Some(entry.si),
                },
                None,
            );
        }
        let mut edits = Vec::new();
        if let Some(si) = f.si
            && entry.si != si.v
        {
            edits.push(SdEdit {
                vs: si.vs,
                ve: si.ve,
                repl: entry.si.to_string(),
            });
        }
        if entry.master {
            if let Some(ref_) = &f.ref_
                && entry.ref_ != trim_space(&ref_.v)
            {
                edits.push(SdEdit {
                    vs: ref_.vs,
                    ve: ref_.ve,
                    repl: entry.ref_.clone(),
                });
            }
            if !f.empty && entry.text != f.text {
                edits.push(SdEdit {
                    vs: f.text_vs,
                    ve: f.text_ve,
                    repl: sd_escape(&entry.text).into_owned(),
                });
            }
        }
        self.emit_edits(&mut edits, f.end);
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct SdDesired<'a> {
    pub(crate) t: Option<&'a str>,
    pub(crate) ref_: Option<&'a str>,
    pub(crate) si: Option<i64>,
}

impl<'a> SdW<'a> {
    /// rebuildF rewrites a formula element with the desired type, ref, si, and text.
    pub(crate) fn rebuild_f(
        &mut self,
        t: Token,
        f: &SdF,
        d: &SdDesired,
        text: Option<&str>,
    ) -> Result<()> {
        self.emit_to(t.start);
        let xml = self.xml;
        let mut sw = ooxml_splice::Writer::default();
        sw.start(t.name(xml));
        let si = d.si.map(|si| si.to_string());
        let mut desired = [
            ("t", d.t, false),
            ("ref", d.ref_, false),
            ("si", si.as_deref(), false),
        ];
        for a in attrs(xml, t) {
            let name = a.name(xml);
            if let Some((_, v, produced)) = desired.iter_mut().find(|(n, ..)| *n == name) {
                if let Some(v) = v {
                    sw.attr(name, v);
                    *produced = true;
                }
                continue;
            }
            if name.contains(':') {
                continue;
            }
            sw.attr(name, &decode_text(a.raw(xml)));
        }
        for (name, v, produced) in desired {
            if let Some(v) = v
                && !produced
            {
                sw.attr(name, v);
            }
        }
        if let Some(text) = text {
            sw.text(text);
        }
        sw.end();
        self.b.push_str(&sw.string()?);
        self.at = f.end;
        Ok(())
    }
}

pub(crate) struct SdEdit {
    pub(crate) vs: i64,
    pub(crate) ve: i64,
    pub(crate) repl: String,
}

impl<'a> SdW<'a> {
    /// emitEdits emits the sorted span edits up to end into the output.
    pub(crate) fn emit_edits(&mut self, edits: &mut [SdEdit], end: i64) {
        gostd::sort::slice(edits, |a, b| a.vs < b.vs);
        for ed in edits {
            self.emit_to(ed.vs);
            self.b.push_str(&ed.repl);
            self.at = ed.ve;
        }
        self.emit_to(end);
    }
}

/// sdMapCoord maps coordinate v through edit e: None for a deletion, an
/// error for a grid overflow.
pub(crate) fn sd_map_coord(v: i64, e: &Edit, limit: i64) -> Result<Option<i64>> {
    if matches!(e.kind, EditKind::InsertRows | EditKind::InsertCols) {
        if v < e.at {
            return Ok(Some(v));
        }
        let nv = v + e.count;
        if nv > limit {
            let construct = if limit == MAX_ROWS {
                "a cell past row 1,048,576"
            } else {
                "a cell past column XFD"
            };
            return Err(Error::of(Refused {
                construct: construct.into(),
                ..Refused::default()
            }));
        }
        return Ok(Some(nv));
    }
    Ok(match v {
        _ if v < e.at => Some(v),
        _ if v < e.at + e.count => None,
        _ => Some(v - e.count),
    })
}

/// SdArray is what an edit does to a cell's array formula or data table.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SdArray {
    /// It has none, or one the edit is entirely before or after.
    Kept,
    /// The edit removes it whole.
    Whole,
    /// The edit cuts it.
    Cut { ref_: String, data_table: bool },
}

/// sdArrayCell reports whether the cell's last <f> is an array formula
/// or data table the edit cuts or removes whole.
pub(crate) fn sd_array_cell(xml: &str, cell: Token, e: &Edit, is_row: bool) -> Result<SdArray> {
    let mut last = None;
    let mut depth = 1i64;
    let mut pos = cell.end;
    while pos < xml.len() as i64 {
        let t = next(xml, pos)?;
        pos = t.end;
        if t.kind == Kind::EndTag {
            depth -= 1;
            if depth > 0 {
                continue;
            }
            let Some(f) = last else {
                return Ok(SdArray::Kept);
            };
            let typ = find_attr(xml, f, "t").map_or(Cow::Borrowed(""), |a| decode_text(a.raw(xml)));
            if typ != "array" && typ != "dataTable" {
                return Ok(SdArray::Kept);
            }
            let ref_ = find_attr(xml, f, "ref").map(|a| decode_text(a.raw(xml)));
            return sd_array_cut(ref_.as_deref(), typ == "dataTable", e, is_row);
        }
        if !t.is_element() {
            continue;
        }
        if depth == 1 && t.local(xml) == "f" {
            last = Some(t);
        }
        if t.kind != Kind::EmptyTag {
            depth += 1;
        }
    }
    Err(errorf!("sheetdata: unclosed element {}", cell.local(xml)))
}

/// sdArrayCut reports whether the array range is wholely deleted or cut by edit e.
pub(crate) fn sd_array_cut(
    ref_: Option<&str>,
    data_table: bool,
    e: &Edit,
    is_row: bool,
) -> Result<SdArray> {
    let Some(ref_) = ref_ else {
        bail!("sheetdata: array or data table without ref");
    };
    let trimmed = trim_space(ref_);
    let Some(r) = parse_range(trimmed) else {
        bail!("sheetdata: invalid ref {}", q(trimmed));
    };
    let (r1, c1, r2, c2) = r.bounds();
    let (lo, hi) = if is_row { (r1, r2) } else { (c1, c2) };
    let cut = || SdArray::Cut {
        ref_: trimmed.to_string(),
        data_table,
    };
    if matches!(e.kind, EditKind::InsertRows | EditKind::InsertCols) {
        return Ok(if e.at > lo && e.at <= hi {
            cut()
        } else {
            SdArray::Kept
        });
    }
    let (d_start, d_end) = (e.at, e.at + e.count - 1);
    Ok(if d_start <= lo && d_end >= hi {
        SdArray::Whole
    } else if d_end < lo || d_start > hi {
        SdArray::Kept
    } else {
        cut()
    })
}

/// sdRowNum is the row number of a <row> tag: its r attribute when it
/// has one (returned with it), else the next row after last.
pub(crate) fn sd_row_num(xml: &str, t: Token, last: &mut i64) -> Result<(i64, Option<Attr>)> {
    let a = find_attr(xml, t, "r");
    let n = if let Some(a) = a {
        let raw = decode_text(a.raw(xml));
        let dec = trim_space(&raw);
        match atoi(dec) {
            Ok(n) if (1..=MAX_ROWS).contains(&n) => n,
            _ => bail!("sheetdata: invalid row r {}", q(dec)),
        }
    } else {
        *last + 1
    };
    if n > MAX_ROWS {
        bail!("sheetdata: row past grid");
    }
    *last = n;
    Ok((n, a))
}

/// sdCellPos is the row and column of a <c> tag in row row: its r
/// attribute when it has one (returned with it), else the next column
/// after lastCol.
pub(crate) fn sd_cell_pos(
    xml: &str,
    t: Token,
    row: i64,
    last_col: &mut i64,
) -> Result<(FormulaCell, Option<Attr>)> {
    let Some(a) = find_attr(xml, t, "r") else {
        let col = *last_col + 1;
        if col > MAX_COLS {
            bail!("sheetdata: cell past grid");
        }
        *last_col = col;
        return Ok((
            FormulaCell {
                row,
                col,
                ..Default::default()
            },
            None,
        ));
    };
    let raw = decode_text(a.raw(xml));
    let dec = trim_space(&raw);
    let Some(cell) = parse_cell(dec) else {
        bail!("sheetdata: invalid cell r {}", q(dec));
    };
    if cell.row != row {
        bail!(
            "sheetdata: cell {dec} names row {} but row is {row}",
            cell.row
        );
    }
    *last_col = cell.col;
    Ok((cell, Some(a)))
}

/// SdAttr is an attribute of an <f>: its value and the span of it.
#[derive(Clone, Copy)]
pub(crate) struct SdAttr<T> {
    pub(crate) v: T,
    pub(crate) vs: i64,
    pub(crate) ve: i64,
}

pub(crate) struct SdF<'a> {
    pub(crate) typ: Cow<'a, str>,
    pub(crate) ref_: Option<SdAttr<Cow<'a, str>>>,
    pub(crate) si: Option<SdAttr<i64>>,
    pub(crate) r1: Option<SdAttr<Cow<'a, str>>>,
    pub(crate) r2: Option<SdAttr<Cow<'a, str>>>,
    pub(crate) text: Cow<'a, str>,
    pub(crate) empty: bool,
    pub(crate) text_vs: i64,
    pub(crate) text_ve: i64,
    pub(crate) end: i64,
}

/// sdParseF reads one <f> tag and its text (decoded), validating si.
pub(crate) fn sd_parse_f(xml: &str, t: Token) -> Result<SdF<'_>> {
    let attr = |name| {
        find_attr(xml, t, name).map(|a| SdAttr {
            v: decode_text(a.raw(xml)),
            vs: a.value_start,
            ve: a.value_end,
        })
    };
    let typ = attr("t").map_or(Cow::Borrowed(""), |a| a.v);
    let mut si = None;
    if let Some(a) = attr("si") {
        let dec = trim_space(&a.v);
        match atoi(dec) {
            Ok(v) if v >= 0 => {
                si = Some(SdAttr {
                    v,
                    vs: a.vs,
                    ve: a.ve,
                })
            }
            _ => bail!("sheetdata: invalid si {}", q(dec)),
        }
    }
    let data_table = typ == "dataTable";
    let ref_ = if data_table || typ == "shared" || typ == "array" {
        attr("ref")
    } else {
        None
    };
    let (r1, r2) = if data_table {
        (attr("r1"), attr("r2"))
    } else {
        (None, None)
    };
    let empty = t.kind == Kind::EmptyTag;
    let (text, text_vs, text_ve, end) = if empty {
        (Cow::Borrowed(""), 0, 0, t.end)
    } else {
        sd_f_text(xml, t)?
    };
    Ok(SdF {
        typ,
        ref_,
        si,
        r1,
        r2,
        text,
        empty,
        text_vs,
        text_ve,
        end,
    })
}

/// sdFText returns the decoded text of the <f> in t, with the content's
/// span [vs, ve) and the element's end. A CDATA section's bytes are
/// text, not references, so they join the decoded text as they are.
pub(crate) fn sd_f_text(xml: &str, t: Token) -> Result<(Cow<'_, str>, i64, i64, i64)> {
    let start = t.end;
    let (content_end, end) = element_end(xml, t)?;
    let mut pos = start;
    let mut text = Cow::Borrowed("");
    while pos < content_end {
        let ct = next(xml, pos)?;
        pos = ct.end;
        let seg = match ct.kind {
            Kind::Text => decode_text(sd_span(xml, ct.start, ct.end)),
            Kind::CData => Cow::Borrowed(sd_span(xml, ct.start + 9, ct.end - 3)),
            _ => bail!("sheetdata: unexpected markup in formula"),
        };
        text += seg;
    }
    Ok((text, start, content_end, end))
}

/// sdEscape escapes a formula text for its element content. A bare
/// > needs no escape there and is left as it was (only ]]> must not
/// > appear in content), so a shifted formula keeps the input's bytes
/// > apart from the references that moved.
pub(crate) fn sd_escape(s: &str) -> Cow<'_, str> {
    if !s.contains(['&', '<', '\r']) && !s.contains("]]>") {
        return Cow::Borrowed(s);
    }
    Cow::Owned(
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('\r', "&#13;")
            .replace("]]>", "]]&gt;"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use EditKind::*;

    fn own() -> Sheets {
        Sheets {
            own: "Budget".into(),
            order: vec!["Budget".into(), "Other".into()],
        }
    }

    fn edit(kind: EditKind, at: i64, count: i64) -> Edit {
        Edit {
            sheet: "Budget".into(),
            kind,
            at,
            count,
        }
    }

    fn run(src: &str, e: &Edit) -> Result<(String, Stats)> {
        sheet_data(src, &own(), e)
    }

    #[test]
    fn rewrites() {
        let array = r#"<sheetData><row r="3"><c r="A3"><f t="array" ref="A3:A4">B3:B4*2</f></c></row><row r="4"><c r="A4"><v>2</v></c></row></sheetData>"#;
        for (src, want, e, adjusted) in [
            (
                r#"<sheetData><row r="1"><c r="A1"><f>A2+1</f></c></row><row r="2" ht="9"><c r="A2"><v>5</v></c></row></sheetData>"#,
                r#"<sheetData><row r="1"><c r="A1"><f>A4+1</f></c></row><row r="4" ht="9"><c r="A4"><v>5</v></c></row></sheetData>"#,
                edit(InsertRows, 2, 2),
                1,
            ),
            (
                r#"<sheetData><row r="1"><c r="A1"><f>SUM(A2:A3)</f></c></row><row r="2"><c r="A2"><v>5</v></c></row><row r="3"><c r="A3"><v>6</v></c></row></sheetData>"#,
                r#"<sheetData><row r="1"><c r="A1"><f>SUM(A2:A2)</f></c></row><row r="2"><c r="A2"><v>6</v></c></row></sheetData>"#,
                edit(DeleteRows, 2, 1),
                1,
            ),
            (
                r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="B1"><f>A1</f></c></row></sheetData>"#,
                r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="C1"><f>A1</f></c></row></sheetData>"#,
                edit(InsertCols, 2, 1),
                0,
            ),
            // Unknown children and attributes are kept; only r and formula
            // text move.
            (
                r#"<sheetData><row r="1" ht="9" spans="1:1"><c r="A1" s="3"><v>1</v></c><c r="B1"><f>A2</f></c></row></sheetData>"#,
                r#"<sheetData><row r="1" ht="9" spans="1:1"><c r="A1" s="3"><v>1</v></c><c r="B1"><f>A3</f></c></row></sheetData>"#,
                edit(InsertRows, 2, 1),
                1,
            ),
            (
                r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c><c r="C1"><v>3</v></c></row></sheetData>"#,
                r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>3</v></c></row></sheetData>"#,
                edit(DeleteCols, 2, 1),
                0,
            ),
            ("<sheetData/>", "<sheetData/>", edit(InsertRows, 1, 1), 0),
            // A moved cell keeps its $-flags; a CDATA formula is shifted and
            // written back as text.
            (
                r#"<sheetData><row r="1"><c r="$A$1"><f><![CDATA[$A$2+1]]></f></c></row></sheetData>"#,
                r#"<sheetData><row r="2"><c r="$A$2"><f>$A$3+1</f></c></row></sheetData>"#,
                edit(InsertRows, 1, 1),
                1,
            ),
            (
                r#"<sheetData><row r="1"><c r="A1"><is><t>x &amp; y</t></is></c><c r="B1"><v>2</v></c></row></sheetData>"#,
                r#"<sheetData><row r="1"><c r="B1"><is><t>x &amp; y</t></is></c><c r="C1"><v>2</v></c></row></sheetData>"#,
                edit(InsertCols, 1, 1),
                0,
            ),
            (
                array,
                r#"<sheetData><row r="4"><c r="A4"><f t="array" ref="A4:A5">B4:B5*2</f></c></row><row r="5"><c r="A5"><v>2</v></c></row></sheetData>"#,
                edit(InsertRows, 1, 1),
                1,
            ),
            (array, "<sheetData></sheetData>", edit(DeleteRows, 3, 2), 0),
            (
                r#"<sheetData><row r="2"><c r="B2"><f t="dataTable" ref="B2:B3" dt2D="0" dtr="0" r1="A1"/></c></row></sheetData>"#,
                r#"<sheetData><row r="3"><c r="B3"><f t="dataTable" ref="B3:B4" dt2D="0" dtr="0" r1="A2"/></c></row></sheetData>"#,
                edit(InsertRows, 1, 1),
                0,
            ),
            (
                r#"<x:sheetData><x:row r="2"><x:c r="A2"><x:f>A3</x:f></x:c></x:row></x:sheetData>"#,
                r#"<x:sheetData><x:row r="3"><x:c r="A3"><x:f>A4</x:f></x:c></x:row></x:sheetData>"#,
                edit(InsertRows, 1, 1),
                1,
            ),
        ] {
            let (got, st) = run(src, &e).unwrap();
            assert_eq!(
                (got.as_str(), st.adjusted.get()),
                (want, adjusted),
                "{src} {e:?}"
            );
        }
    }

    #[test]
    fn rewrites_shared_groups() {
        let same_row = r#"<sheetData><row r="1"><c r="B1"><f t="shared" ref="B1:B3" si="0">A1*2</f></c></row><row r="2"><c r="B2"><f t="shared" si="0"/></c></row><row r="3"><c r="B3"><f t="shared" si="0"/></c></row></sheetData>"#;
        let below = r#"<sheetData><row r="1"><c r="B1"><f t="shared" ref="B1:B3" si="0">A2</f></c></row><row r="2"><c r="B2"><f t="shared" si="0"/></c></row><row r="3"><c r="B3"><f t="shared" si="0"/></c></row></sheetData>"#;
        for (src, want, e) in [
            (
                same_row,
                r#"<sheetData><row r="1"><c r="B1"><f t="shared" ref="B1:B4" si="0">A1*2</f></c></row><row r="3"><c r="B3"><f t="shared" si="0"/></c></row><row r="4"><c r="B4"><f t="shared" si="0"/></c></row></sheetData>"#,
                edit(InsertRows, 2, 1),
            ),
            (
                same_row,
                r#"<sheetData><row r="1"><c r="B1"><f t="shared" si="0" ref="B1:B2">A1*2</f></c></row><row r="2"><c r="B2"><f t="shared" si="0"/></c></row></sheetData>"#,
                edit(DeleteRows, 1, 1),
            ),
            (
                below,
                r#"<sheetData><row r="1"><c r="B1"><f>A3</f></c></row><row r="3"><c r="B3"><f t="shared" si="0" ref="B3:B4">A4</f></c></row><row r="4"><c r="B4"><f t="shared" si="0"/></c></row></sheetData>"#,
                edit(InsertRows, 2, 1),
            ),
        ] {
            assert_eq!(run(src, &e).unwrap().0, want, "{e:?}");
        }
    }

    #[test]
    fn refuses() {
        for (src, e) in [
            (
                r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:A3">B1:B3</f></c></row></sheetData>"#,
                edit(InsertRows, 2, 1),
            ),
            (
                r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:C1">B1:C1+1</f></c></row></sheetData>"#,
                edit(InsertCols, 2, 1),
            ),
            (
                r#"<sheetData><row r="2"><c r="B2"><f t="dataTable" ref="B2:B3" r1="A1"/></c></row></sheetData>"#,
                edit(InsertRows, 3, 1),
            ),
            (
                r#"<sheetData><row r="1048576"><c r="A1048576"><v>1</v></c></row></sheetData>"#,
                edit(InsertRows, 1, 1),
            ),
        ] {
            let err = run(src, &e).unwrap_err();
            assert!(err.find::<Refused>().is_some(), "{src}");
        }
        let src = r#"<sheetData><row r="1"><c r="A1"><f>A2</f></c></row><row r="2"/></sheetData>"#;
        let (_, st) = run(src, &edit(DeleteRows, 2, 1)).unwrap();
        assert_eq!(*st.ref_errors.borrow(), ["A1"]);
    }

    #[test]
    fn holds_what_goes_past_the_grid() {
        let src = r#"<sheetData><row r="1"/> <row r="1048576" ht="9"><c r="A1048576" s="1"/></row></sheetData>"#;
        let (out, _, held) = sheet_data_held(src, &own(), &edit(InsertRows, 2, 1), 0).unwrap();
        assert_eq!(out, r#"<sheetData><row r="1"/></sheetData>"#);
        let xml = r#" <row r="1048576" ht="9"><c r="A1048576" s="1"/></row>"#.to_string();
        assert_eq!(*held.rows.borrow(), [HeldRow { num: 1048577, xml }]);
        // Without holding it is dropped, and the text before it stays.
        assert_eq!(
            run(src, &edit(InsertRows, 2, 1)).unwrap().0,
            r#"<sheetData><row r="1"/> </sheetData>"#
        );
    }

    #[test]
    fn unlexed_formulas() {
        for src in [
            r#"<sheetData><row r="2"><c r="B2"><f>#N/D1</f></c></row></sheetData>"#,
            r#"<sheetData><row r="2"><c r="B2"><f t="array" ref="B2">#N/D1</f></c></row></sheetData>"#,
            r#"<sheetData><row r="2"><c r="B2"><f t="shared" ref="B2:B3" si="0">#N/D1</f></c></row><row r="3"><c r="B3"><f t="shared" si="0"/></c></row></sheetData>"#,
        ] {
            let err = run(src, &edit(InsertCols, 4, 34)).unwrap_err();
            let want = Unlexed {
                target: "sheet:Budget".into(),
                where_: "Budget!B2".into(),
                text: "#N/D1".into(),
            };
            assert_eq!(err.with_as(Unlexed::clone), Some(want), "{src}");
        }
        // A shift that leaves the formula lexing as it did is not refused.
        assert!(
            run(
                r#"<sheetData><row r="2"><c r="B2"><f>#N/D1</f></c></row></sheetData>"#,
                &edit(InsertCols, 4, 1)
            )
            .is_ok()
        );
    }

    #[test]
    fn implicit_positions() {
        let cells =
            "<sheetData><row><c><v>1</v></c><c><v>2</v></c><c><v>3</v></c></row></sheetData>";
        let rows = "<sheetData><row><c><v>1</v></c></row><row><c><v>2</v></c></row><row><c><v>3</v></c></row></sheetData>";
        for (src, want, kind, at) in [
            (
                "<sheetData><row><c><f>A2</f></c></row></sheetData>",
                "<sheetData><row r='2'><c r='A2'><f>A3</f></c></row></sheetData>",
                InsertRows,
                1,
            ),
            (
                cells,
                "<sheetData><row><c r='B1'><v>1</v></c><c r='C1'><v>2</v></c><c r='D1'><v>3</v></c></row></sheetData>",
                InsertCols,
                1,
            ),
            (
                cells,
                "<sheetData><row><c><v>1</v></c><c r='C1'><v>2</v></c><c r='D1'><v>3</v></c></row></sheetData>",
                InsertCols,
                2,
            ),
            (cells, cells, InsertCols, 4),
            (
                cells,
                "<sheetData><row><c r='A1'><v>2</v></c><c r='B1'><v>3</v></c></row></sheetData>",
                DeleteCols,
                1,
            ),
            (
                cells,
                "<sheetData><row><c><v>1</v></c><c r='B1'><v>3</v></c></row></sheetData>",
                DeleteCols,
                2,
            ),
            (cells, cells, DeleteCols, 4),
            (
                rows,
                "<sheetData><row r='2'><c r='A2'><v>1</v></c></row><row r='3'><c r='A3'><v>2</v></c></row><row r='4'><c r='A4'><v>3</v></c></row></sheetData>",
                InsertRows,
                1,
            ),
            (
                rows,
                "<sheetData><row><c><v>1</v></c></row><row r='3'><c r='A3'><v>2</v></c></row><row r='4'><c r='A4'><v>3</v></c></row></sheetData>",
                InsertRows,
                2,
            ),
            (rows, rows, InsertRows, 4),
            (
                rows,
                "<sheetData><row r='1'><c r='A1'><v>2</v></c></row><row r='2'><c r='A2'><v>3</v></c></row></sheetData>",
                DeleteRows,
                1,
            ),
            (
                rows,
                "<sheetData><row><c><v>1</v></c></row><row r='2'><c r='A2'><v>3</v></c></row></sheetData>",
                DeleteRows,
                2,
            ),
            (rows, rows, DeleteRows, 4),
            (
                r#"<sheetData><row><c s="1"><v>1</v></c></row></sheetData>"#,
                r#"<sheetData><row><c r='B1' s="1"><v>1</v></c></row></sheetData>"#,
                InsertCols,
                1,
            ),
            (
                "<sheetData><row><c/></row></sheetData>",
                "<sheetData><row r='2'><c r='A2'/></row></sheetData>",
                InsertRows,
                1,
            ),
            (
                "<x:sheetData><x:row><x:c><v>1</v></x:c></x:row></x:sheetData>",
                "<x:sheetData><x:row><x:c r='B1'><v>1</v></x:c></x:row></x:sheetData>",
                InsertCols,
                1,
            ),
        ] {
            assert_eq!(
                run(src, &edit(kind, at, 1)).unwrap().0,
                want,
                "{src} {kind:?} {at}"
            );
        }
        // Insert followed by its inverse delete restores implicit rows
        // and cells, including the saved fuzz seed's shape.
        let two = "<sheetData><row><c></c><c></c></row></sheetData>";
        for (src, kind, at) in [
            (two, InsertCols, 2),
            (two, InsertCols, 1),
            (rows, InsertRows, 1),
            (rows, InsertRows, 2),
        ] {
            let e = edit(kind, at, 1);
            let (out, _) = run(src, &e).unwrap();
            assert_eq!(run(&out, &e.inverse()).unwrap().0, src, "via {out}");
        }
    }

    #[test]
    fn escapes_formula_text() {
        assert_eq!(sd_escape("A1>2"), "A1>2");
        assert_eq!(sd_escape("a&b<c\r]]>"), "a&amp;b&lt;c&#13;]]&gt;");
    }
}
