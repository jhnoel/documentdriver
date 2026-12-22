use crate::*;
use gostd::Result;
use gostd::fmt::q;
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::rc::Rc;
use xlsx_formula::{Edit, EditKind, MAX_COLS, MAX_ROWS};

// The deleted side of rulings C7 and B52: formatting alone an insert
// pushes past row 1,048,576 or column XFD (a cols run, a row's
// attributes, a cell with only a style) is held for the rest of the
// plan (internal/xlsx/shift) and cut only if it is still past the grid
// when the plan ends; the result then lists the rows or columns it held,
// by their input numbers, where the output differs: a line is listed
// when it held formatting when it was pushed off and the output's line
// of that number reads differently. A cols run that still reaches XFD
// with the same attributes leaves the last column reading as before and
// lists nothing; a row with no attributes and no cells held nothing.

/// edgeBand is the lines one insert pushes past the grid, read before it
/// runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EdgeBand {
    pub(crate) sheet: String,
    pub(crate) rows: bool,
    /// lo and hi are the lines pushed off, in the frame before the
    /// insert; before is what each of them that held formatting held
    /// (edgeLines).
    pub(crate) lo: i64,
    pub(crate) hi: i64,
    pub(crate) before: BTreeMap<i64, String>,
}

/// edgeBefore returns the band op pushes past the grid and what its lines
/// hold, read before op runs; nil when op is not a row.insert or
/// column.insert, when no line of the band holds anything, or when the
/// sheet cannot be read (the op then refuses on its own).
///
/// Cost: for a row insert, the sheet's pending edits flushed (as the
/// insert does first anyway, Sheet.Pieces) and its index's last rows; a
/// scan of the band's rows only when one of them exists. For a column
/// insert, the cols element and one scan of the sheet for cells in the
/// band's columns.
pub(crate) fn edge_before(
    ws: &Rc<xlsx_edit::Workspace>,
    op: &dyn xlsx_ops::Spec,
) -> Option<EdgeBand> {
    let op: &dyn Any = op;
    let (sheet, rows, at, position, count, limit) =
        if let Some(o) = op.downcast_ref::<xlsx_ops::RowInsert>() {
            (&o.at.sheet, true, o.at.from, &o.position, o.count, MAX_ROWS)
        } else {
            let o = op.downcast_ref::<xlsx_ops::ColumnInsert>()?;
            (
                &o.at.sheet,
                false,
                o.at.from,
                &o.position,
                o.count,
                MAX_COLS,
            )
        };
    let at = at + i64::from(position.0 == xlsx_ops::AFTER);
    let lo = at.max(limit.wrapping_sub(insert_count(count)).wrapping_add(1));
    if lo > limit || lo < 1 {
        return None;
    }
    let s = ws.sheet(sheet).ok()?;
    if rows {
        s.pieces().ok()?;
        if !rows_in_band(&s, lo) {
            return None;
        }
    }
    let before = edge_lines(&s, rows, lo, limit, None).ok()?;
    (!before.is_empty()).then(|| EdgeBand {
        sheet: sheet.clone(),
        rows,
        lo,
        hi: limit,
        before,
    })
}

/// insertCount is an insert's count (default 1).
pub(crate) fn insert_count(c: Option<i64>) -> i64 {
    c.unwrap_or(1)
}

/// rowsInBand reports whether the index of s holds a row numbered lo or
/// more.
pub(crate) fn rows_in_band(s: &xlsx_edit::Sheet, lo: i64) -> bool {
    s.index()
        .is_some_and(|ix| ix.rows() > 0 && ix.row(ix.rows() - 1).0 >= lo)
}

/// rowsIn returns the numbers of the rows the index of s holds from lo
/// to hi, ascending, walking its rows from the last (rows are in order).
pub(crate) fn rows_in(s: &xlsx_edit::Sheet, lo: i64, hi: i64) -> Vec<i64> {
    let Some(ix) = s.index() else {
        return Vec::new();
    };
    let nums = (0..ix.rows()).rev().map(|i| ix.row(i).0);
    let mut out: Vec<i64> = nums
        .take_while(|&num| num >= lo)
        .filter(|&num| num <= hi)
        .collect();
    out.reverse();
    out
}

/// edgeLines returns what each line lo..hi of s holds (rows: the row's
/// attributes but r and spans, and its cells; columns: the attributes of
/// the cols run covering it but min and max, and its cells), keyed by
/// line, for the lines that hold anything; with only set, for those
/// lines alone. A cell is its row or column, its style, and whether it
/// holds a value or formula.
pub(crate) fn edge_lines(
    s: &xlsx_edit::Sheet,
    rows: bool,
    lo: i64,
    hi: i64,
    only: Option<&BTreeSet<i64>>,
) -> Result<BTreeMap<i64, String>> {
    let wanted = |line: i64| only.is_none_or(|only| only.contains(&line));
    let mut out: BTreeMap<i64, String> = BTreeMap::new();
    if rows {
        for l in rows_in(s, lo, hi).into_iter().filter(|&l| wanted(l)) {
            let mut b = String::new();
            for a in s.row_attrs(l)?.unwrap_or_default() {
                if a.name != "r" && a.name != "spans" {
                    let _ = write!(b, " {}={}", a.name, q(&a.value));
                }
            }
            if !b.is_empty() {
                // A row with no attributes but r and spans holds
                // nothing of its own (ruling B52).
                b.insert_str(0, "row");
                *out.entry(l).or_default() += &b;
            }
        }
    } else {
        for r in col_run_attrs(s)? {
            for c in (r.min.max(lo)..=r.max.min(hi)).filter(|&c| wanted(c)) {
                let line = out.entry(c).or_default();
                *line += "col";
                *line += &r.attrs;
            }
        }
    }
    let (r1, c1, r2, c2) = if rows {
        (lo, 1, hi, MAX_COLS)
    } else {
        (1, lo, MAX_ROWS, hi)
    };
    s.each(r1, c1, r2, c2, &mut |c| {
        let (line, at) = if rows { (c.row, c.col) } else { (c.col, c.row) };
        if wanted(line) {
            let filled = c.raw.has_v || c.raw.has_is || c.raw.f.present;
            let _ = write!(
                out.entry(line).or_default(),
                " c{at}:{}:{}:{filled}",
                c.raw.s,
                c.raw.sok
            );
        }
        Ok(())
    })?;
    Ok(out)
}

/// colRun is one col element of a sheet's cols: its span and its
/// attributes but min and max, as written (name="value" pairs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ColRun {
    pub(crate) min: i64,
    pub(crate) max: i64,
    pub(crate) attrs: String,
}

/// colRunAttrs returns the runs of every cols element of s, in order;
/// none when it has no cols.
pub(crate) fn col_run_attrs(s: &xlsx_edit::Sheet) -> Result<Vec<ColRun>> {
    let mut out = Vec::new();
    let Some(xml) = s.element("cols")? else {
        return Ok(out);
    };
    let xml: &str = &xml;
    let mut pos = 0;
    while pos < xml.len() as i64 {
        let t = ooxml_xmlscan::next(xml, pos)?;
        if !t.is_element() {
            pos = t.end;
            continue;
        }
        let (_, end) = ooxml_xmlscan::element_end(xml, t)?;
        let elem = &xml[t.start as usize..end as usize];
        for r in xlsx_sheet::col_runs(elem)?.1 {
            let mut attrs = String::new();
            for a in ooxml_xmlscan::attrs(elem, r.tag) {
                let name = a.name(elem);
                if name != "min" && name != "max" {
                    let _ = write!(attrs, " {name}={}", q(&a.value(elem)));
                }
            }
            out.push(ColRun {
                min: r.min,
                max: r.max,
                attrs,
            });
        }
        pos = end;
    }
    Ok(out)
}

/// edgeRecord is what one insert pushed past the grid that held
/// formatting: the lines, by input number, with what each held then.
#[derive(Clone)]
pub(crate) struct EdgeRecord {
    /// in is the sheet's input name; s the sheet (the output is read
    /// from it when the plan ends).
    pub(crate) in_: String,
    pub(crate) s: Rc<xlsx_edit::Sheet>,
    pub(crate) rows: bool,
    /// lines are the input numbers of the lines pushed off, ascending,
    /// and before what each held (edgeLines).
    pub(crate) lines: Vec<i64>,
    pub(crate) before: Vec<String>,
}

impl Origins {
    /// edgeHeld records what insert b pushed past the grid, by input line
    /// number (lines an earlier op of the plan made are left out). It is
    /// called after the insert ran and before step records its edit, so
    /// b's lines are in the frame of the plan's earlier edits.
    pub(crate) fn edge_held(
        &self,
        b: EdgeBand,
        ws: &Rc<xlsx_edit::Workspace>,
    ) -> Option<EdgeRecord> {
        let in_ = self.sheet(&b.sheet)?;
        let s = ws.sheet(&b.sheet).ok()?;
        let mut r = EdgeRecord {
            in_,
            s,
            rows: b.rows,
            lines: Vec::new(),
            before: Vec::new(),
        };
        for (l, before) in b.before {
            if let [run] = self.input_runs(&r.in_, b.rows, [l, l])[..] {
                r.lines.push(run[0]);
                r.before.push(before);
            }
        }
        (!r.lines.is_empty()).then_some(r)
    }
}

/// isRowEdit reports whether e inserts or deletes rows.
pub(crate) fn is_row_edit(e: &Edit) -> bool {
    matches!(e.kind, EditKind::InsertRows | EditKind::DeleteRows)
}

impl Origins {
    /// edgeCut returns, when the plan has ended, the deleted addresses of
    /// the lines recs held that are still past the grid (their input number
    /// carried through every edit of the plan on the sheet lands past the
    /// last row or column) and whose number reads differently in the output
    /// than it read when pushed off: each run of consecutive lines of one
    /// record as one address, in the input's numbering, records in plan
    /// order. A line a later delete brought back is not listed; nor is one
    /// on a sheet the plan deleted.
    pub(crate) fn edge_cut(
        &self,
        ws: &Rc<xlsx_edit::Workspace>,
        recs: &[EdgeRecord],
    ) -> Vec<String> {
        let mut out = Vec::new();
        for r in recs {
            let now = match ws.sheet(&r.s.name()) {
                Ok(now) if Rc::ptr_eq(&now, &r.s) => now,
                _ => continue,
            };
            if r.rows && now.pieces().is_err() {
                continue;
            }
            let limit = if r.rows { MAX_ROWS } else { MAX_COLS };
            let past: BTreeSet<i64> = r
                .lines
                .iter()
                .copied()
                .filter(|&l| self.forward(&r.in_, r.rows, l) > limit)
                .collect();
            let (Some(&lo), Some(&hi)) = (past.first(), past.last()) else {
                continue;
            };
            // One pass over the sheet for every line; when it fails, each
            // line is read alone, so that only an unreadable one is cut.
            let after = edge_lines(&now, r.rows, lo, hi, Some(&past));
            let same = |l: i64, before: &str| {
                let reads =
                    |m: &BTreeMap<i64, String>| m.get(&l).map_or("", String::as_str) == before;
                match &after {
                    Ok(m) => reads(m),
                    Err(_) => edge_lines(&now, r.rows, l, l, None).is_ok_and(|m| reads(&m)),
                }
            };
            let lines = r.lines.iter().zip(&r.before);
            let cut: Vec<i64> = lines
                .filter(|(l, before)| past.contains(l) && !same(**l, before))
                .map(|(l, _)| *l)
                .collect();
            let address = if r.rows {
                xlsx_model::rows
            } else {
                xlsx_model::cols
            };
            out.extend(
                cut.chunk_by(|a, b| a + 1 == *b)
                    .map(|run| address(&r.in_, run[0], run[run.len() - 1])),
            );
        }
        out
    }

    /// forward returns where input line l of the sheet whose input name is
    /// in lies after every edit of the plan on it along the axis (rows or
    /// columns), on a grid with no last line: what an insert pushed past the
    /// edge is past it by that much, and a delete brings it back.
    pub(crate) fn forward(&self, in_: &str, rows: bool, mut l: i64) -> i64 {
        let edits = self
            .edits
            .get(&casefold::simple(in_))
            .map_or(&[][..], Vec::as_slice);
        for e in edits.iter().filter(|e| is_row_edit(e) == rows) {
            if l < e.at {
                continue;
            }
            match e.kind {
                EditKind::InsertRows | EditKind::InsertCols => l += e.count,
                EditKind::DeleteRows | EditKind::DeleteCols => l -= e.count,
            }
        }
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_past_the_grid_comes_back_with_a_delete() {
        let edit = |kind, at, count| Edit {
            sheet: "S".into(),
            kind,
            at,
            count,
        };
        let mut o = Origins::default();
        o.edits.insert(
            casefold::simple("S"),
            vec![
                edit(EditKind::InsertCols, 1, 3),
                edit(EditKind::InsertRows, 1, 9),
            ],
        );
        assert_eq!(o.forward("S", false, MAX_COLS), MAX_COLS + 3);
        assert_eq!(o.forward("s", true, 1), 10);
        o.edits
            .get_mut(&casefold::simple("S"))
            .unwrap()
            .push(edit(EditKind::DeleteCols, 1, 3));
        assert_eq!(o.forward("S", false, MAX_COLS), MAX_COLS);
        assert_eq!(o.forward("Other", false, 7), 7);
    }
}
