use crate::*;
use gostd::Result;
use std::rc::Rc;
use xlsx_formula::{MAX_COLS, MAX_ROWS, RangeKind};

/// shownLines returns deleted with each row and column address (in the
/// input's numbering, as origins lists them) cut to the lines the input
/// held something in (R1: deleted lists only what read showed in the
/// input; an empty row is not a unit that went away). A line holds
/// something when the input stores in it a cell with a value, a formula
/// or a style other than the default, a row element with attributes
/// other than r and spans, or a cols run with attributes other than min
/// and max (what the edge rule C7 counts, edgeLines). An address whose
/// lines held nothing is left out; one whose held lines are not
/// consecutive is listed as their runs, in order. Other addresses are
/// kept as they are, and so is a line address on a sheet the input
/// cannot read (what it held cannot be derived).
///
/// Cost: nothing when deleted holds no row or column address; otherwise
/// the input opened once (its workbook) and, per address, its sheet's
/// index (rows) or cols and one scan of its band.
pub(crate) fn shown_lines(input: &Rc<Vec<u8>>, deleted: Vec<String>) -> Result<Vec<String>> {
    let mut opened = None;
    let out = cut_lines(input, deleted, &mut opened);
    if let Some((pkg, ws)) = opened {
        if let Some(ws) = ws {
            // An open sheet and its workspace hold each other: release
            // the input's sheets with it.
            xlsx_edit::Workspace::drop(&ws);
        }
        if let Err(err) = pkg.close()
            && out.is_ok()
        {
            return Err(gostd::errorf!(wrap err; "apply: close the reopened input: {err}"));
        }
    }
    out
}

/// Reopened is the input opened again: its package, and its workspace
/// unless the edit layer refused it.
type Reopened = (Rc<opc::Package>, Option<Rc<xlsx_edit::Workspace>>);

/// reopen returns the workspace of the input, opened into opened on the
/// first call.
fn reopen(input: &Rc<Vec<u8>>, opened: &mut Option<Reopened>) -> Result<Rc<xlsx_edit::Workspace>> {
    if let Some((_, Some(ws))) = opened {
        return Ok(ws.clone());
    }
    let failed = |err: gostd::Error| gostd::errorf!(wrap err; "apply: reopen the input: {err}");
    let pkg = opc::open_shared(input, opc::default_limits()).map_err(failed)?;
    let ws = &mut opened.insert((pkg.clone(), None)).1;
    Ok(ws.insert(xlsx_edit::new(&pkg).map_err(failed)?).clone())
}

/// cut_lines is shown_lines, leaving in opened the input it opened.
fn cut_lines(
    input: &Rc<Vec<u8>>,
    deleted: Vec<String>,
    opened: &mut Option<Reopened>,
) -> Result<Vec<String>> {
    let mut out = Vec::with_capacity(deleted.len());
    for d in deleted {
        let r = match xlsx_model::parse_ref(&d) {
            Ok(r) if r.kind == xlsx_model::REF_RANGE && r.range.kind != RangeKind::Cells => r,
            _ => {
                out.push(d);
                continue;
            }
        };
        let ws = reopen(input, opened)?;
        let rows = r.range.kind == RangeKind::Rows;
        let (r1, c1, r2, c2) = r.range.bounds();
        let (lo, hi) = if rows { (r1, r2) } else { (c1, c2) };
        let Ok(held) = ws
            .sheet(&r.sheet)
            .and_then(|s| held_lines(&s, rows, lo, hi))
        else {
            out.push(d);
            continue;
        };
        let address = if rows {
            xlsx_model::rows
        } else {
            xlsx_model::cols
        };
        let mut at = lo;
        for run in held.chunk_by(|a, b| a == b) {
            let next = at + run.len() as i64;
            if run[0] {
                out.push(address(&r.sheet, at, next - 1));
            }
            at = next;
        }
    }
    Ok(out)
}

/// heldLines reports, for each line lo..hi of s (rows when rows, else
/// columns), whether it holds something as shownLines counts it.
pub(crate) fn held_lines(s: &xlsx_edit::Sheet, rows: bool, lo: i64, hi: i64) -> Result<Vec<bool>> {
    let mut held = vec![false; (hi - lo + 1).max(0) as usize];
    if rows {
        for l in rows_in(s, lo, hi) {
            let attrs = s.row_attrs(l)?.unwrap_or_default();
            if attrs.iter().any(|a| a.name != "r" && a.name != "spans") {
                held[(l - lo) as usize] = true;
            }
        }
    } else {
        for r in col_run_attrs(s)? {
            if !r.attrs.is_empty() {
                for c in r.min.max(lo)..=r.max.min(hi) {
                    held[(c - lo) as usize] = true;
                }
            }
        }
    }
    let (r1, c1, r2, c2) = if rows {
        (lo, 1, hi, MAX_COLS)
    } else {
        (1, lo, MAX_ROWS, hi)
    };
    s.each(r1, c1, r2, c2, &mut |c| {
        let raw = &c.raw;
        if c.exists && (raw.has_v || raw.has_is || raw.f.present || !raw.sok || raw.s != 0) {
            let line = if rows { c.row } else { c.col };
            held[(line - lo) as usize] = true;
        }
        Ok(())
    })?;
    Ok(held)
}
