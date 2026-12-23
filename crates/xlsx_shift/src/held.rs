use crate::*;
use gostd::Result;
use gostd::strings::trim_space;
use ooxml_xmlscan::{
    AttrEdit, Edit as SpanEdit, Kind, Token, attrs, edit_tag, element_end, find_attr, next,
};
use std::rc::Rc;
use xlsx_edit::{Held, HeldCell, HeldCol, HeldRow, Piece, Sheet};
use xlsx_formula::{Edit, EditKind, MAX_COLS, MAX_ROWS, column_name, parse_cell};

// What an insert pushes past the grid is held for the rest of the plan
// (ruling B52): a plan's intermediate states are not files, so it is
// cut only when the plan ends, and a later delete that pulls the edge
// back brings it back. Apply keeps it on the sheet (edit.Held), moves it
// with every structural edit of the sheet (moveHeld) and puts back what
// comes inside the grid (putBack). Held formatting is never in the
// sheet's text, so whatever is still held when the plan ends is not
// written.

/// cloneHeld returns a copy of h that Apply can change before it knows
/// the edit succeeds (an empty Held for nil).
pub(crate) fn clone_held(h: Option<&Held>) -> Rc<Held> {
    Rc::new(h.cloned().unwrap_or_default())
}

/// addHeld adds what an insert just pushed past the grid (nh, positions
/// after the edit) to h and keeps each list in order.
pub(crate) fn add_held(h: &Held, nh: Option<&Held>) {
    let Some(nh) = nh else {
        return;
    };
    h.rows.borrow_mut().extend_from_slice(&nh.rows.borrow());
    h.cells.borrow_mut().extend_from_slice(&nh.cells.borrow());
    h.cols.borrow_mut().extend_from_slice(&nh.cols.borrow());
    if !nh.cols_tags.borrow()[0].is_empty() {
        h.cols_tags.borrow_mut().clone_from(&nh.cols_tags.borrow());
    }
    h.rows.borrow_mut().sort_by_key(|r| r.num);
    h.cells.borrow_mut().sort_by_key(|c| (c.row, c.col));
    h.cols.borrow_mut().sort_by_key(|c| c.min);
}

/// moveHeld moves what h holds (positions before e) through e, the
/// sheet's structural edit: rows and columns past the edge move with the
/// lines after the edit, a held cell in rows a delete removes goes with
/// them, and the cells of a held row follow a column edit
/// (shiftRowCells; a cell of it pushed past XFD is lost: it lies past
/// both edges). It returns what e brings back inside the grid, at its
/// positions after e, and leaves in h what is still past the grid.
pub(crate) fn move_held(h: &Held, e: &Edit) -> Result<Rc<Held>> {
    if h.empty() {
        return Ok(Rc::default());
    }
    let (mut back_rows, mut back_cells, mut back_cols) = (Vec::new(), Vec::new(), Vec::new());
    let end = e.at.wrapping_add(e.count).wrapping_sub(1);
    let shift = |n: i64| match e.kind {
        EditKind::InsertRows | EditKind::InsertCols => n.wrapping_add(e.count),
        EditKind::DeleteRows | EditKind::DeleteCols => n.wrapping_sub(e.count),
    };
    if matches!(e.kind, EditKind::InsertRows | EditKind::DeleteRows) {
        let mut rows = Vec::new();
        for mut r in h.rows.take() {
            r.num = shift(r.num);
            if r.num <= MAX_ROWS {
                back_rows.push(r);
            } else {
                rows.push(r);
            }
        }
        h.rows.replace(rows);
        h.cells.borrow_mut().retain_mut(|c| {
            if c.row >= e.at {
                if e.kind == EditKind::DeleteRows && c.row <= end {
                    return false;
                }
                c.row = shift(c.row);
            }
            true
        });
        return Ok(Rc::new(Held {
            rows: back_rows.into(),
            ..Default::default()
        }));
    }
    let mut cols = Vec::new();
    for mut c in h.cols.take() {
        (c.min, c.max) = (shift(c.min), shift(c.max));
        if c.max <= MAX_COLS {
            back_cols.push(c);
        } else if c.min <= MAX_COLS {
            cols.push(HeldCol {
                min: MAX_COLS + 1,
                max: c.max,
                xml: element_only(&c.xml).to_string(),
                tail: true,
            });
            back_cols.push(HeldCol { max: MAX_COLS, ..c });
        } else {
            cols.push(c);
        }
    }
    h.cols.replace(cols);
    let mut cells = Vec::new();
    for mut c in h.cells.take() {
        c.col = shift(c.col);
        if c.col <= MAX_COLS && c.row <= MAX_ROWS {
            back_cells.push(c);
        } else {
            cells.push(c);
        }
    }
    h.cells.replace(cells);
    let mut rows = h.rows.take();
    for r in &mut rows {
        r.xml = shift_row_cells(&r.xml, e)?;
    }
    h.rows.replace(rows);
    Ok(Rc::new(Held {
        cells: back_cells.into(),
        cols: back_cols.into(),
        ..Default::default()
    }))
}

/// elementOnly returns x without the text before its first element.
pub(crate) fn element_only(x: &str) -> &str {
    match first_element(x) {
        Some(t) => &x[t.start as usize..],
        None => x,
    }
}

/// firstElement returns the first start or empty tag of x.
pub(crate) fn first_element(x: &str) -> Option<Token> {
    let mut pos = 0;
    while pos < x.len() as i64 {
        let t = next(x, pos).ok()?;
        if t.is_element() {
            return Some(t);
        }
        pos = t.end;
    }
    None
}

/// putBackRows inserts the rows and cells of back into sd, the sheet's
/// new sheetData, in one pass over its rows: rows after the last row,
/// cells after the last child of their row, each with the text that was
/// before it. What cannot go in as text (a row with no content element,
/// a sheetData with none) is returned in later, for the edit layer. A
/// cell whose row is not there any more is not put back.
pub(crate) fn put_back_rows(sd: &str, back: &Held) -> Result<(String, Rc<Held>)> {
    let (mut later_rows, mut later_cells) = (Vec::<HeldRow>::new(), Vec::<HeldCell>::new());
    let root = next(sd, 0)?;
    let mut edits = Vec::new();
    let back_cells = back.cells.borrow().clone();
    let mut cells = &back_cells[..];
    let (mut last, mut last_row) = (root.end, 0);
    if root.kind == Kind::StartTag {
        let mut pos = root.end;
        while pos < sd.len() as i64 {
            let t = next(sd, pos)?;
            if t.kind == Kind::EndTag {
                break;
            }
            if !t.is_element() {
                pos = t.end;
                continue;
            }
            let (c_end, end) = element_end(sd, t)?;
            pos = end;
            if t.local(sd) != "row" {
                continue;
            }
            last = end;
            let (n, _) = sd_row_num(sd, t, &mut last_row)?;
            while cells.first().is_some_and(|c| c.row < n) {
                cells = &cells[1..];
            }
            let mine;
            (mine, cells) = cells.split_at(cells.iter().take_while(|c| c.row == n).count());
            if mine.is_empty() {
                continue;
            }
            if t.kind == Kind::EmptyTag {
                later_cells.extend_from_slice(mine);
                continue;
            }
            let mut text = String::new();
            for c in mine {
                text.push_str(&retarget_cell(&c.xml, n, c.col)?);
            }
            let at = last_child_end(sd, t, c_end);
            edits.push(SpanEdit {
                start: at,
                end: at,
                text,
            });
        }
    }
    let back_rows = back.rows.borrow().clone();
    if !back_rows.is_empty() {
        if root.kind != Kind::StartTag {
            later_rows = back_rows;
        } else {
            let mut text = String::new();
            for r in &back_rows {
                text.push_str(&renumber_row(&r.xml, r.num)?);
            }
            edits.push(SpanEdit {
                start: last,
                end: last,
                text,
            });
        }
    }
    let out = ooxml_xmlscan::apply(sd, &mut edits)?;
    Ok((
        out,
        Rc::new(Held {
            rows: later_rows.into(),
            cells: later_cells.into(),
            ..Default::default()
        }),
    ))
}

/// lastChildEnd returns where the last child element of the element
/// starting at t (content ending at cEnd) ends, or t.End when it has none.
pub(crate) fn last_child_end(x: &str, t: Token, c_end: i64) -> i64 {
    let mut last = t.end;
    let mut pos = t.end;
    while pos < c_end {
        let Ok(c) = next(x, pos) else {
            return last;
        };
        if !c.is_element() {
            pos = c.end;
            continue;
        }
        let Ok((_, end)) = element_end(x, c) else {
            return last;
        };
        (last, pos) = (end, end);
    }
    last
}

/// renumberRow returns held row text x (the text before the row and the
/// row) with the row's r and its cells' r naming row num.
pub(crate) fn renumber_row(x: &str, num: i64) -> Result<String> {
    let Some(t) = first_element(x) else {
        return Ok(x.to_string());
    };
    let mut edits = Vec::new();
    let want = num.to_string();
    if let Some(a) = find_attr(x, t, "r")
        && a.value(x) != want
    {
        edits.push(SpanEdit {
            start: a.value_start,
            end: a.value_end,
            text: want,
        });
    }
    if t.kind == Kind::StartTag {
        let (c_end, _) = element_end(x, t)?;
        let mut pos = t.end;
        while pos < c_end {
            let c = next(x, pos)?;
            if !c.is_element() {
                pos = c.end;
                continue;
            }
            (_, pos) = element_end(x, c)?;
            if c.local(x) != "c" {
                continue;
            }
            let Some(a) = find_attr(x, c, "r") else {
                continue;
            };
            let Some(cell) = parse_cell(trim_space(&a.value(x))) else {
                continue;
            };
            let want = format!("{}{num}", column_name(cell.col));
            if want != a.value(x) {
                edits.push(SpanEdit {
                    start: a.value_start,
                    end: a.value_end,
                    text: want,
                });
            }
        }
    }
    ooxml_xmlscan::apply(x, &mut edits)
}

/// retargetCell returns held cell text x (the text before the cell and
/// the cell) with the cell's r naming row and col.
pub(crate) fn retarget_cell(x: &str, row: i64, col: i64) -> Result<String> {
    let Some(t) = first_element(x) else {
        return Ok(x.to_string());
    };
    let want = format!("{}{row}", column_name(col));
    if find_attr(x, t, "r").is_some_and(|a| a.value(x) == want) {
        return Ok(x.to_string());
    }
    let tag = edit_tag(
        x,
        t,
        &[AttrEdit {
            name: "r".into(),
            value: want,
            remove: false,
        }],
    )?;
    Ok(format!(
        "{}{tag}{}",
        &x[..t.start as usize],
        &x[t.end as usize..]
    ))
}

/// putBackCols puts the held columns back into cols ("" when the sheet
/// has none: the element is made from tags, the cols element's own tags
/// when an insert emptied it).
pub(crate) fn put_back_cols(cols: &str, back: &[HeldCol], tags: &[String; 2]) -> Result<String> {
    if cols.is_empty() {
        let mut b = tags[0].clone();
        for c in back {
            b.push_str(&set_min_max(&c.xml, c.min, c.max)?);
        }
        b.push_str(&tags[1]);
        return Ok(b);
    }
    let (_, runs) = xlsx_sheet::col_runs(cols)?;
    let Some(r) = runs.last() else {
        return put_back_cols("", back, tags);
    };
    let mut edits = Vec::new();
    let mut text = String::new();
    for c in back {
        if c.tail && r.max == c.min - 1 && same_format(cols, r.tag, &c.xml) {
            edits.push(SpanEdit {
                start: r.max_attr.value_start,
                end: r.max_attr.value_end,
                text: c.max.to_string(),
            });
            continue;
        }
        text.push_str(&set_min_max(&c.xml, c.min, c.max)?);
    }
    if !text.is_empty() {
        edits.push(SpanEdit {
            start: r.end,
            end: r.end,
            text,
        });
    }
    ooxml_xmlscan::apply(cols, &mut edits)
}

/// setMinMax returns held col text x with its col element's min and max
/// set to lo and hi.
pub(crate) fn set_min_max(x: &str, lo: i64, hi: i64) -> Result<String> {
    let Some(t) = first_element(x) else {
        return Ok(x.to_string());
    };
    let set = |name: &str, v: i64| AttrEdit {
        name: name.into(),
        value: v.to_string(),
        remove: false,
    };
    let tag = edit_tag(x, t, &[set("min", lo), set("max", hi)])?;
    Ok(format!(
        "{}{tag}{}",
        &x[..t.start as usize],
        &x[t.end as usize..]
    ))
}

/// sameFormat reports whether the col tag t of cols and the col element
/// of held text x have the same attributes but min and max, in order.
pub(crate) fn same_format(cols: &str, t: Token, x: &str) -> bool {
    first_element(x).is_some_and(|u| format_attrs(cols, t) == format_attrs(x, u))
}

/// formatAttrs returns the attributes of tag t of x but min and max, as
/// name=value lines in order.
pub(crate) fn format_attrs(x: &str, t: Token) -> String {
    let mut b = String::new();
    for a in attrs(x, t) {
        let n = a.name(x);
        if n != "min" && n != "max" {
            b.push_str(n);
            b.push('=');
            b.push_str(&a.value(x));
            b.push('\n');
        }
    }
    b
}

/// restoreHeld puts back (what an edit brought inside the grid again)
/// into the edited sheet's new pieces: sdPiece and colsPiece are the
/// indices of sheetData and cols (-1 when absent). It returns the cols
/// element to add when the sheet has none and columns come back (made
/// from held's cols tags, which it then clears; none when held has no
/// tags), and what must go back through the edit layer (putBackLater).
pub(crate) fn restore_held(
    pieces: &mut [Piece],
    sd_piece: i64,
    cols_piece: i64,
    back: &Held,
    held: &Held,
) -> Result<(String, Rc<Held>)> {
    let mut later = Rc::default();
    if back.empty() {
        return Ok((String::new(), later));
    }
    if (!back.rows.borrow().is_empty() || !back.cells.borrow().is_empty())
        && let Ok(i) = usize::try_from(sd_piece)
    {
        let (rows, more) = put_back_rows(&pieces[i].xml, back)?;
        (pieces[i].xml, later) = (rows.into(), more);
    }
    let back_cols = back.cols.borrow().clone();
    if back_cols.is_empty() {
        return Ok((String::new(), later));
    }
    let piece = usize::try_from(cols_piece).ok();
    let cols = piece.map_or("", |i| &pieces[i].xml);
    let tags = held.cols_tags.borrow().clone();
    if cols.is_empty() && tags[0].is_empty() {
        return Ok((String::new(), later));
    }
    let out = put_back_cols(cols, &back_cols, &tags)?;
    held.cols_tags.take();
    if let Some(i) = piece {
        pieces[i].xml = out.into();
        return Ok((String::new(), later));
    }
    Ok((out, later))
}

/// putBackLater puts back through the edit layer of s what putBackRows
/// could not put back as text: each row's attributes (but r and spans)
/// and cells, and each cell.
pub(crate) fn put_back_later(s: &Sheet, later: &Held) -> Result<()> {
    let rows = later.rows.borrow().clone();
    for r in &rows {
        let x = renumber_row(&r.xml, r.num)?;
        let Some(t) = first_element(&x) else {
            continue;
        };
        let row_attrs: Vec<_> = attrs(&x, t)
            .filter(|a| !matches!(a.name(&x), "r" | "spans"))
            .map(|a| xlsx_edit::AttrEdit {
                name: a.name(&x).to_string(),
                value: a.value(&x).into_owned(),
                remove: false,
            })
            .collect();
        if !row_attrs.is_empty() {
            s.set_row_attrs(r.num, &row_attrs)?;
        }
        if t.kind != Kind::StartTag {
            continue;
        }
        let (c_end, _) = element_end(&x, t)?;
        each_cell(&x, t.end, c_end, &mut |c, end, col| {
            s.set_cell(r.num, col, sd_span(&x, c.start, end))
        })?;
    }
    let cells = later.cells.borrow().clone();
    for c in &cells {
        let x = retarget_cell(element_only(&c.xml), c.row, c.col)?;
        s.set_cell(c.row, c.col, &x)?;
    }
    Ok(())
}

/// eachCell calls fn for each c child of a row whose content is
/// x[from:to], with the element's end and its column (its r, or the
/// column after the previous cell's).
pub(crate) fn each_cell(
    x: &str,
    from: i64,
    to: i64,
    fn_: &mut dyn FnMut(Token, i64, i64) -> Result<()>,
) -> Result<()> {
    let mut col = 0;
    let mut pos = from;
    while pos < to {
        let c = next(x, pos)?;
        if !c.is_element() {
            pos = c.end;
            continue;
        }
        let (_, end) = element_end(x, c)?;
        pos = end;
        if c.local(x) != "c" {
            continue;
        }
        col += 1;
        if let Some(cell) = find_attr(x, c, "r").and_then(|a| parse_cell(trim_space(&a.value(x)))) {
            col = cell.col;
        }
        fn_(c, end, col)?;
    }
    Ok(())
}

/// shiftRowCells returns held row text x (the text before the row and
/// the row) with its cells moved by column edit e: a cell at or after an
/// insert moves right (one pushed past XFD goes, with the text before
/// it), a cell a delete removes goes, and one after it moves left; a
/// moved cell's r names its new column (one with no r gains one).
pub(crate) fn shift_row_cells(x: &str, e: &Edit) -> Result<String> {
    let Some(t) = first_element(x).filter(|t| t.kind == Kind::StartTag) else {
        return Ok(x.to_string());
    };
    let (c_end, _) = element_end(x, t)?;
    let row = find_attr(x, t, "r")
        .and_then(|a| gostd::strconv::atoi(trim_space(&a.value(x))).ok())
        .unwrap_or(0);
    let end = e.at.wrapping_add(e.count).wrapping_sub(1);
    let mut prev_end = t.end;
    let mut edits = Vec::new();
    each_cell(x, t.end, c_end, &mut |c, cell_end, col| {
        let lead = prev_end;
        prev_end = cell_end;
        if col < e.at {
            return Ok(());
        }
        let mut nc = col.wrapping_add(e.count);
        if e.kind == EditKind::DeleteCols {
            if col <= end {
                edits.push(SpanEdit {
                    start: lead,
                    end: cell_end,
                    text: String::new(),
                });
                return Ok(());
            }
            nc = col.wrapping_sub(e.count);
        }
        if nc > MAX_COLS {
            edits.push(SpanEdit {
                start: lead,
                end: cell_end,
                text: String::new(),
            });
            return Ok(());
        }
        let r = find_attr(x, c, "r")
            .and_then(|a| parse_cell(trim_space(&a.value(x))))
            .map_or(row, |cell| cell.row);
        if r < 1 {
            return Ok(());
        }
        let value = format!("{}{r}", column_name(nc));
        let text = edit_tag(
            x,
            c,
            &[AttrEdit {
                name: "r".into(),
                value,
                remove: false,
            }],
        )?;
        edits.push(SpanEdit {
            start: c.start,
            end: c.end,
            text,
        });
        Ok(())
    })?;
    ooxml_xmlscan::apply(x, &mut edits)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Columns held for a cols element without col elements come back as the
    /// sheet's only ones.
    #[test]
    fn put_back_into_cols_without_runs() {
        let back = [HeldCol {
            min: 16384,
            max: 16384,
            xml: r#"<col min="16385" max="16385" width="9"/>"#.into(),
            tail: true,
        }];
        let tags = ["<cols>".to_string(), "</cols>".to_string()];
        for cols in ["", "<cols/>", "<cols></cols>"] {
            assert_eq!(
                put_back_cols(cols, &back, &tags).unwrap(),
                r#"<cols><col min="16384" max="16384" width="9"/></cols>"#,
                "{cols:?}"
            );
        }
    }
}
