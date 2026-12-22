use crate::*;
use gostd::{Result, bail};
use ooxml_xmlscan::Edit as SpanEdit;
use std::rc::Rc;
use xlsx_edit::{Held, HeldCol};
use xlsx_formula::{Edit, EditKind, MAX_COLS};

/// ShiftCols rewrites a <cols> element for e (chunk K8b): a column insert
/// moves runs at or after the point and widens a run that spans it (the
/// new columns take the run's attributes, as Excel does) and clips a
/// run at column XFD, dropping a run it pushes wholly past it (Excel
/// drops the formatting of columns pushed off the sheet; a run to 16384
/// keeps its end there); a delete shortens or removes the runs it
/// covers; a row edit returns xml as it is. Runs stay sorted and
/// disjoint; "" when every run goes.
pub fn shift_cols(xml: &str, e: &Edit) -> Result<String> {
    Ok(shift_cols_(xml, e, false)?.0)
}

/// shiftCols is ShiftCols; with hold, the columns an insert pushes past
/// XFD are returned in a Held (ruling B52) at their positions after e: a
/// run pushed off whole with the text before it, the clipped columns of
/// a run that stays as a Tail, and the cols element's own tags when no
/// run is left.
pub(crate) fn shift_cols_(xml: &str, e: &Edit, hold: bool) -> Result<(String, Option<Rc<Held>>)> {
    if matches!(e.kind, EditKind::InsertRows | EditKind::DeleteRows) || xml.is_empty() {
        return Ok((xml.to_string(), None));
    }
    if e.at < 1
        || e.at > MAX_COLS
        || e.count < 1
        || e.count > MAX_COLS
        || (e.kind == EditKind::DeleteCols && e.count > MAX_COLS - e.at + 1)
    {
        bail!("invalid column edit");
    }
    let (root, runs) = xlsx_sheet::col_runs(xml)?;
    let mut held = Vec::new();
    let mut edits = Vec::new();
    let mut kept = 0;
    let mut prev_end = root.end;
    for run in &runs {
        let (mut lo, mut hi) = (run.min, run.max);
        let lead = prev_end;
        prev_end = run.end;
        if e.kind == EditKind::InsertCols {
            if lo >= e.at {
                lo += e.count;
            }
            if hi >= e.at {
                hi += e.count;
            }
            if lo > MAX_COLS {
                // Every column of the run is pushed past XFD: its
                // formatting goes, as Excel drops it, or is held with
                // the text before it.
                let mut start = run.start;
                if hold {
                    start = lead;
                    held.push(HeldCol {
                        min: lo,
                        max: hi,
                        xml: sd_span(xml, lead, run.end).to_string(),
                        tail: false,
                    });
                }
                edits.push(SpanEdit {
                    start,
                    end: run.end,
                    text: String::new(),
                });
                continue;
            }
            if hi > MAX_COLS && hold {
                held.push(HeldCol {
                    min: MAX_COLS + 1,
                    max: hi,
                    xml: sd_span(xml, run.start, run.end).to_string(),
                    tail: true,
                });
            }
            hi = hi.min(MAX_COLS);
        } else {
            let end_delete = e.at + e.count - 1;
            if hi >= e.at {
                if lo > end_delete {
                    lo -= e.count;
                    hi -= e.count;
                } else if lo >= e.at && hi <= end_delete {
                    edits.push(SpanEdit {
                        start: run.start,
                        end: run.end,
                        text: String::new(),
                    });
                    continue;
                } else {
                    lo = lo.min(e.at);
                    if hi > end_delete {
                        hi -= e.count;
                    } else {
                        hi = e.at - 1;
                    }
                }
            }
        }
        kept += 1;
        if lo == run.min && hi == run.max {
            continue;
        }
        edits.push(SpanEdit {
            start: run.min_attr.value_start,
            end: run.min_attr.value_end,
            text: lo.to_string(),
        });
        edits.push(SpanEdit {
            start: run.max_attr.value_start,
            end: run.max_attr.value_end,
            text: hi.to_string(),
        });
    }
    let mut out = String::new();
    let mut cols_tags = <[String; 2]>::default();
    if kept > 0 {
        out = ooxml_xmlscan::apply(xml, &mut edits)?;
    } else if !held.is_empty() {
        let (_, end) = ooxml_xmlscan::element_end(xml, root)?;
        cols_tags = [
            sd_span(xml, root.start, root.end).to_string(),
            sd_span(xml, prev_end, end).to_string(),
        ];
    }
    let held = hold.then(|| {
        Rc::new(Held {
            cols: held.into(),
            cols_tags: cols_tags.into(),
            ..Default::default()
        })
    });
    Ok((out, held))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_cols() {
        use EditKind::*;
        for (src, want, kind, at, count) in [
            (
                r#"<cols><col min="2" max="5" width="9"/></cols>"#,
                r#"<cols><col min="2" max="3" width="9"/></cols>"#,
                DeleteCols,
                3,
                2,
            ),
            (
                r#"<cols><col max='5' min='2'/></cols>"#,
                r#"<cols><col max='7' min='2'/></cols>"#,
                InsertCols,
                3,
                2,
            ),
            (
                r#"<cols><col min="2" max="5"/></cols>"#,
                "",
                DeleteCols,
                1,
                8,
            ),
            (
                r#"<cols><col min="2" max="5"/></cols>"#,
                r#"<cols><col min="2" max="5"/></cols>"#,
                InsertRows,
                1,
                1,
            ),
            (
                r#"<cols><!-- <col min="1" max="1"/> --><col min="2" max="2"/></cols>"#,
                r#"<cols><!-- <col min="1" max="1"/> --><col min="3" max="3"/></cols>"#,
                InsertCols,
                2,
                1,
            ),
            (
                r#"<cols><col min="1" max="1"></col><col min="3" max="3"/></cols>"#,
                r#"<cols><col min="2" max="2"/></cols>"#,
                DeleteCols,
                1,
                1,
            ),
            // A run to the last column keeps its end there.
            (
                r#"<cols><col min="2" max="16384"/></cols>"#,
                r#"<cols><col min="3" max="16384"/></cols>"#,
                InsertCols,
                2,
                1,
            ),
        ] {
            let e = Edit {
                kind,
                at,
                count,
                ..Default::default()
            };
            assert_eq!(shift_cols(src, &e).unwrap(), want, "{src} {e:?}");
        }
    }
}
