use crate::*;
use gostd::errors;
use gostd::strconv::{atoi, itoa};
use ooxml_xmlscan::{self as xmlscan, Edit};
use std::rc::Rc;
use xlsx_formula::EditKind::{DeleteCols, DeleteRows, InsertRows};
use xlsx_sheet::{CommentsPart, ThreadedComment, VML};

/// Shifted is a part after a structural edit and how many of its comments, or
/// comment boxes, went with their cells. No text is no change.
type Shifted = (Option<String>, usize);

/// after is where the edit e puts cell (row, col): None for a deleted one.
fn after(e: &xlsx_formula::Edit, row: i64, col: i64) -> Option<(i64, i64)> {
    let rows = matches!(e.kind, InsertRows | DeleteRows);
    let i = if rows { row } else { col };
    let to = match e.kind {
        _ if i < e.at => i,
        DeleteRows | DeleteCols if i < e.at + e.count => return None,
        DeleteRows | DeleteCols => i - e.count,
        _ => i + e.count,
    };
    Some(if rows { (to, col) } else { (row, to) })
}

/// ref_edit puts ref_ into the ref attribute of the element that starts at
/// start.
fn ref_edit(xml: &str, start: i64, ref_: String) -> gostd::Result<Edit> {
    let t = xmlscan::next(xml, start)?;
    let a = xmlscan::find_attr(xml, t, "ref").ok_or_else(|| errors::new("a comment has no ref"))?;
    Ok(Edit {
        start: a.value_start,
        end: a.value_end,
        text: ref_,
    })
}

/// cut takes the span from start to end out.
fn cut(start: i64, end: i64) -> Edit {
    Edit {
        start,
        end,
        text: String::new(),
    }
}

/// applied is xml with edits made, None without one.
fn applied(xml: &str, mut edits: Vec<Edit>) -> gostd::Result<Option<String>> {
    if edits.is_empty() {
        return Ok(None);
    }
    xmlscan::apply(xml, &mut edits).map(Some)
}

/// comments_shift moves each comment of the comments part xml (read as part)
/// with its cell through e. A deleted cell's comment goes, and so do the last
/// authors when only such comments name them (no authorId shifts).
fn comments_shift(
    xml: &str,
    part: &CommentsPart,
    e: &xlsx_formula::Edit,
) -> gostd::Result<Shifted> {
    let mut edits = Vec::new();
    let mut gone = 0;
    // kept is how many authors stay: up to the last one a comment that stays
    // names, all when one names none that can be read.
    let (mut kept, mut dropped) = (0, std::collections::HashSet::new());
    for c in &part.comments {
        if !c.cell_ok {
            return Err(errors::new(format!(
                "a comment's cell {} cannot be read",
                gostd::strconv::quote(&c.ref_)
            )));
        }
        let to = after(e, c.row, c.col);
        if to.is_none() {
            gone += 1;
            edits.push(cut(c.start, c.end));
            dropped.insert(c.author_id);
            continue;
        }
        kept = kept.max(if c.author_ok {
            c.author_id + 1
        } else {
            i64::MAX
        });
        if let Some((row, col)) = to.filter(|to| *to != (c.row, c.col)) {
            edits.push(ref_edit(xml, c.start, comment_ref(row, col))?);
        }
    }
    for (i, span) in part.author_spans.iter().enumerate().rev() {
        if (i as i64) < kept || !dropped.contains(&(i as i64)) {
            break;
        }
        edits.push(cut(span[0], span[1]));
    }
    Ok((applied(xml, edits)?, gone))
}

/// threads_shift moves each comment of the threaded comments part xml (read
/// as list) with its cell through e; those of a deleted cell go, a thread as
/// a whole.
fn threads_shift(
    xml: &str,
    list: &[ThreadedComment],
    e: &xlsx_formula::Edit,
) -> gostd::Result<Shifted> {
    let mut edits = Vec::new();
    let mut gone = 0;
    for c in list {
        if !c.cell_ok {
            return Err(errors::new(format!(
                "a threaded comment's cell {} cannot be read",
                gostd::strconv::quote(&c.ref_)
            )));
        }
        match after(e, c.row, c.col) {
            None => {
                gone += 1;
                edits.push(cut(c.start, c.end));
            }
            Some(to) if to == (c.row, c.col) => {}
            Some((row, col)) => edits.push(ref_edit(xml, c.start, comment_ref(row, col))?),
        }
    }
    Ok((applied(xml, edits)?, gone))
}

/// notes_shift moves each note's box of the VML drawing xml (read as m) with
/// its cell through e: x:Row, x:Column and the rows or columns of x:Anchor,
/// by as much as the cell moves, so that the box keeps its size. A deleted
/// cell's box goes. Every other shape stays as it is.
fn notes_shift(xml: &str, m: &VML, e: &xlsx_formula::Edit) -> gostd::Result<Shifted> {
    let (mut edits, gone) = vml_drop_notes(m, |row, col| after(e, row, col).is_none());
    for s in m.shapes.iter().filter(|s| s.note && s.cell_ok) {
        if let Some((row, col)) = after(e, s.row, s.col)
            && (row, col) != (s.row, s.col)
        {
            box_edits(
                xml,
                [s.start, s.end],
                [row, col],
                [row - s.row, col - s.col],
                &mut edits,
            )?;
        }
    }
    Ok((applied(xml, edits)?, gone))
}

/// box_edits puts the note shape at span on cell to (1-based), its box moved
/// by rows and columns.
fn box_edits(
    xml: &str,
    span: [i64; 2],
    to: [i64; 2],
    by: [i64; 2],
    edits: &mut Vec<Edit>,
) -> gostd::Result<()> {
    let mut i = span[0];
    while i < span[1] {
        let t = xmlscan::next(xml, i)?;
        i = t.end;
        let local = if t.is_element() { t.local(xml) } else { "" };
        if !matches!(local, "Row" | "Column" | "Anchor") {
            continue;
        }
        let (content_end, end) = xmlscan::element_end(xml, t)?;
        let text = &xml[t.end as usize..content_end as usize];
        i = end;
        match local {
            "Row" => number_edit(text, t.end, |_| to[0] - 1, edits)?,
            "Column" => number_edit(text, t.end, |_| to[1] - 1, edits)?,
            _ => anchor_edits(text, t.end, by, edits)?,
        }
    }
    Ok(())
}

/// number_edit replaces the number text, which is at offset at, by put of it.
fn number_edit(
    text: &str,
    at: i64,
    put: impl Fn(i64) -> i64,
    edits: &mut Vec<Edit>,
) -> gostd::Result<()> {
    let digits = text.trim();
    let n = atoi(digits).map_err(|_| {
        errors::new(format!(
            "a comment box's place {} is not a number",
            gostd::strconv::quote(digits)
        ))
    })?;
    let to = put(n);
    if to != n {
        let start = at + (text.len() - text.trim_start().len()) as i64;
        edits.push(Edit {
            start,
            end: start + digits.len() as i64,
            text: itoa(to),
        });
    }
    Ok(())
}

/// anchor_edits moves the x:Anchor text (left column, offset, top row,
/// offset, right column, offset, bottom row, offset), at offset at, by rows
/// and columns, less where the box would leave the grid.
fn anchor_edits(text: &str, at: i64, by: [i64; 2], edits: &mut Vec<Edit>) -> gostd::Result<()> {
    let fields: Vec<&str> = text.split(',').collect();
    if fields.len() != 8 {
        return Err(errors::new("a comment box's anchor is not eight numbers"));
    }
    for (first, last, by, max) in [(2, 6, by[0], MAX_ROW0), (0, 4, by[1], MAX_COL0)] {
        let place = |i: usize| atoi(fields[i].trim()).unwrap_or_default();
        let by = if by < 0 {
            by.max(-place(first).max(0))
        } else {
            by.min(max.saturating_sub(place(last)).max(0))
        };
        for i in [first, last] {
            let before: usize = fields[..i].iter().map(|f| f.len() + 1).sum();
            let moved = |n: i64| n.saturating_add(by);
            number_edit(fields[i], at + before as i64, moved, edits)?;
        }
    }
    Ok(())
}

/// move_comments moves the comments of sheet s through the structural edit e,
/// each with its box and its thread, and takes those of deleted cells away
/// with theirs. A part left without a comment or a shape goes, as with
/// comment.delete.
///
/// operation_failed at at: a comment that would leave the grid.
/// unreadable_target at at: as load_comments, a drawing that cannot be read,
/// and a part another sheet uses too.
pub(crate) fn move_comments(
    env: &Env,
    s: &Rc<xlsx_edit::Sheet>,
    e: &xlsx_formula::Edit,
) -> gostd::Result<()> {
    let st = load_comments(env, s)?;
    let unreadable = |err: gostd::Error| unreadable_comments(s, err.to_string());
    let past = |row: i64, col: i64| {
        after(e, row, col).is_some_and(|(r, c)| r > MAX_ROW0 + 1 || c > MAX_COL0 + 1)
    };
    if let Some(c) = st.list.comments.iter().find(|c| past(c.row, c.col)) {
        let at = xlsx_model::cell(&s.name(), c.row, c.col);
        let detail = format!("the comment at {at} would leave the sheet");
        return Err(Rejection {
            detail: detail.clone(),
            ..refuse(
                cli::CODE_OPERATION_FAILED,
                "at",
                format!("the edit cannot be made: {detail}"),
            )
        }
        .into());
    }
    let (comments, gone) = comments_shift(&st.xml, &st.list, e).map_err(unreadable)?;
    if let Some(xml) = comments {
        st.refuse_shared(&[&st.part])?;
        if gone == st.list.comments.len() {
            s.drop_rel_part(&st.rid, &st.part)?;
        } else {
            env.ws.set_part_text(&st.part, &xml)?;
        }
    }
    for t in s
        .rel_type_suffix("/threadedComment")
        .map_err(link_rels_err)?
    {
        let xml = part_text(env, &t.part).map_err(unreadable)?;
        let list = xlsx_sheet::read_threaded(&xml).map_err(unreadable)?;
        let (threads, gone) = threads_shift(&xml, &list, e).map_err(unreadable)?;
        if let Some(xml) = threads {
            st.refuse_shared(&[&t.part])?;
            if gone == list.len() {
                s.drop_rel_part(&t.rid, &t.part)?;
            } else {
                env.ws.set_part_text(&t.part, &xml)?;
            }
        }
    }
    if st.vml_part.is_empty() {
        return Ok(());
    }
    if let Some(err) = &st.vml_err {
        return Err(st.vml_unreadable(err));
    }
    let (boxes, gone) =
        notes_shift(&st.vmlxml, &st.vml, e).map_err(|err| st.vml_unreadable(&err))?;
    let Some(xml) = boxes else {
        return Ok(());
    };
    st.refuse_shared(&[&st.vml_part])?;
    if gone == st.vml.shapes.len() {
        return st.drop_drawing(env, &xml);
    }
    env.ws.set_part_text(&st.vml_part, &xml)
}
