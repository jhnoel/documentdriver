use super::*;
use std::fmt::Write;

/// The table frames of slide1 on the slide table.xml (merged cells, line
/// ids, two mc:AlternateContent branches, a default namespace, sizes out
/// of range), each edited by one line of table.plans, are the bytes, or
/// the error, table.golden records from the Go implementation.
#[test]
fn edits() {
    let mut out = String::new();
    for plan in include_str!("table.plans").lines() {
        let w = deck("minimal", &[(SLIDE1, include_str!("table.xml").into())]);
        let f: Vec<&str> = plan.split(' ').collect();
        let int = |i: usize| f[i].parse::<i64>().unwrap();
        let r = w.resolve(&format!("slide1#{}", f[0])).unwrap();
        let line = if f[2] == "column" {
            Line::Columns
        } else {
            Line::Rows
        };
        let done = match f[1] {
            // ids that collide, so that unused_id has to probe
            "insert" => w.insert_lines(&r, line, int(3), int(4), f[5] == "after", &mut |k| {
                k.bytes().map(u32::from).sum::<u32>() % 11
            }),
            "delete" => w.delete_lines(&r, line, int(3), int(4)),
            _ => w.table_cell(&r, int(2), int(3)).and_then(|h| {
                h.replace_paragraphs(&vec![Some(b"<a:p/>".to_vec()); h.branches() as usize])
            }),
        };
        writeln!(out, "# {plan}").unwrap();
        if let Err(err) = done {
            writeln!(out, "{err}").unwrap();
            continue;
        }
        for b in counterparts(w.find(&r.part, &r.id, r.ord).unwrap()).unwrap() {
            writeln!(out, "{}", text(b.bytes())).unwrap();
        }
        w.verify().unwrap();
    }
    for (got, want) in out.lines().zip(include_str!("table.golden").lines()) {
        assert_eq!(got, want);
    }
    assert_eq!(out, include_str!("table.golden"));
}

#[test]
fn unused_ids() {
    let used = [3, 4, u32::MAX, 0].into();
    assert_eq!(unused_id(&used, &mut |attempt| attempt as u32 + 3), 5);
    assert_eq!(unused_id(&used, &mut |_| u32::MAX), 1);
}

/// repeated_spans is a slide with a 5 by 5 table, s2, that has a 3 by 3 block
/// at row 2 cell 2 stating its spans as PowerPoint and Google Slides do:
/// gridSpan again on each row's first merged cell, rowSpan on each column's.
fn repeated_spans() -> String {
    let cell = |r: usize, c: usize| {
        let block = (1..=3).contains(&r) && (1..=3).contains(&c);
        let attrs: String = [
            (c == 1, r#" gridSpan="3""#),
            (r == 1, r#" rowSpan="3""#),
            (c > 1, r#" hMerge="1""#),
            (r > 1, r#" vMerge="1""#),
        ]
        .iter()
        .filter(|(on, _)| block && *on)
        .map(|(_, a)| *a)
        .collect();
        format!("<a:tc{attrs}/>")
    };
    let rows: String = (0..5)
        .map(|r| {
            let cells: String = (0..5).map(|c| cell(r, c)).collect();
            format!(r#"<a:tr h="10">{cells}</a:tr>"#)
        })
        .collect();
    format!(
        concat!(
            r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#,
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="T"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="0" y="0"/><a:ext cx="50" cy="50"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">"#,
            r#"<a:tbl><a:tblPr/><a:tblGrid>{}</a:tblGrid>{}</a:tbl></a:graphicData></a:graphic></p:graphicFrame></p:spTree></p:cSld></p:sld>"#,
        ),
        r#"<a:gridCol w="10"/>"#.repeat(5),
        rows
    )
}

/// Every insert and delete of one or two rows or columns of a table whose
/// merged cells repeat the block's spans leaves a table that reads back
/// whole, its block written as before, new cells included: each first cell
/// of a row (column) repeats the anchor's gridSpan (rowSpan); only a delete
/// that cuts the anchor off is refused.
#[test]
fn repeated_spans_follow() {
    for (line, how) in [Line::Rows, Line::Columns]
        .iter()
        .flat_map(|l| ["before", "after", "delete"].map(|how| (*l, how)))
    {
        for (at, count) in (1..=5).flat_map(|at| [(at, 1), (at, 2)]) {
            let what = format!("{line:?} {how} {at} {count}");
            let w = deck("minimal", &[(SLIDE1, repeated_spans())]);
            let r = w.resolve("slide1#2").unwrap();
            let mut along = 3;
            if how == "delete" {
                if at + count > 6 {
                    continue;
                }
                let done = w.delete_lines(&r, line, at, count);
                if at <= 2 && at + count > 2 {
                    let err = done.unwrap_err().to_string();
                    assert!(err.contains("cuts a merged cell"), "{what}: {err}");
                    continue;
                }
                done.unwrap();
                along -= (at..at + count).filter(|l| (2..=4).contains(l)).count();
            } else {
                let after = how == "after";
                w.insert_lines(&r, line, at, count, after, &mut |_| 1)
                    .unwrap();
                let boundary = at + i64::from(after);
                if (3..=4).contains(&boundary) {
                    along += count as usize;
                }
            }
            w.verify().unwrap();
            let frame = w.find(&r.part, &r.id, r.ord).unwrap();
            let grid = pptx_derive::read_table(pptx_derive::table_elem(frame).flatten());
            assert!(grid.cells_err.is_none(), "{what}");
            let (rows, cols) = match line {
                Line::Rows => (along as i64, 3),
                Line::Columns => (3, along as i64),
            };
            // The block's cells, row by row: spans, hMerge and vMerge.
            let block: Vec<_> = grid
                .cells
                .iter()
                .flatten()
                .map(|c| (c.row_span, c.grid_span, c.h_merge, c.v_merge))
                .filter(|c| *c != (1, 1, false, false))
                .collect();
            let want: Vec<_> = (0..rows)
                .flat_map(|r| (0..cols).map(move |c| (r, c)))
                .map(|(r, c)| {
                    let rs = if r == 0 { rows } else { 1 };
                    let gs = if c == 0 { cols } else { 1 };
                    (rs, gs, c > 0, r > 0)
                })
                .collect();
            assert_eq!(block, want, "{what}");
        }
    }
}
