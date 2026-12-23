//! The laws of row.insert, row.delete, column.insert and column.delete. A
//! target is a table whose grid, widths, heights and stored size read shows;
//! its value is that shape, with the operations that make it. The shape an
//! operation leads to comes from an oracle written here from the contract,
//! not from the implementation: spans grow when an insertion falls strictly
//! inside them and shrink by the lines deleted from them, and new cells are
//! empty.
use crate::deck_test as decks;
use crate::laws_shape_text_test::*;
use crate::laws_table_test::owns_frame;
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use gostd::rand::Rand;
use laws::{Suite, Target, TempDir};
use pptx_model::{Object, Table};
use pptx_ops_edit::Line::{self, Columns, Rows};

/// Cell is one cell of a shape: its text (E when its HTML shows none, N
/// without a text body) and spans; a cell merged away has nothing else.
#[derive(Clone, Default)]
struct Cell {
    merged: bool,
    text: String,
    cols: usize,
    rows: usize,
}

/// Shape is a table's shape as read shows it, in EMU: the frame's size, the
/// widths, heights and cells; and the plan operations that make it from the
/// table as read.
#[derive(Clone)]
struct Shape {
    w: f64,
    h: f64,
    cols: Vec<f64>,
    rows: Vec<f64>,
    cells: Vec<Vec<Cell>>,
    ops: String,
}

/// has_text reports whether html shows text beside its tags.
fn has_text(html: &str) -> bool {
    let mut pieces = html.split('<');
    let before = pieces.next().unwrap_or_default();
    let after = pieces
        .filter_map(|p| p.split_once('>'))
        .map(|(_, text)| text);
    std::iter::once(before)
        .chain(after)
        .any(|text| !text.trim().is_empty())
}

impl Shape {
    /// of is the shape of a read table, None where read does not show all
    /// of it.
    fn of(o: &Object) -> Option<Shape> {
        let table = o.table.borrow();
        let Table {
            cols: Some(cols),
            rows: Some(rows),
            cells: Some(cells),
        } = &**table.as_ref()?
        else {
            return None;
        };
        let frame = o.stored.as_ref().filter(|_| !cells.is_empty())?;
        let cell = |c: &pptx_model::ModelCell| {
            if c.merged {
                return Cell {
                    merged: true,
                    ..Cell::default()
                };
            }
            let text = if !c.has_text {
                "N"
            } else if has_text(&c.html) {
                &c.html
            } else {
                "E"
            };
            Cell {
                merged: false,
                text: text.into(),
                cols: c.col_span.max(1) as usize,
                rows: c.row_span.max(1) as usize,
            }
        };
        let cells = cells
            .iter()
            .map(|row| row.iter().map(cell).collect())
            .collect();
        Some(Shape {
            w: frame.w,
            h: frame.h,
            cols: cols.clone(),
            rows: rows.clone(),
            cells,
            ops: String::new(),
        })
    }

    /// show is the shape without its operations.
    fn show(&self) -> String {
        let cell = |c: &Cell| {
            if c.merged {
                "M".into()
            } else {
                format!("{} {}x{}", c.text, c.cols, c.rows)
            }
        };
        let cells: Vec<Vec<String>> = self
            .cells
            .iter()
            .map(|row| row.iter().map(cell).collect())
            .collect();
        format!(
            "frame {} x {}; cols {:?}; rows {:?}; {cells:?}",
            self.w, self.h, self.cols, self.rows
        )
    }

    /// turned is the shape along l as rows: itself, or with rows and columns
    /// exchanged. Turning twice gives the shape back.
    fn turned(&self, l: Line) -> Shape {
        if l == Rows {
            return self.clone();
        }
        let turn = |c: &Cell| Cell {
            cols: c.rows,
            rows: c.cols,
            ..c.clone()
        };
        let cells = (0..self.cols.len())
            .map(|c| self.cells.iter().map(|row| turn(&row[c])).collect())
            .collect();
        Shape {
            w: self.h,
            h: self.w,
            cols: self.rows.clone(),
            rows: self.cols.clone(),
            cells,
            ops: self.ops.clone(),
        }
    }

    /// inserted is the oracle of an insert of k lines along l before line p
    /// (0-based), of line at's size.
    fn inserted(&self, l: Line, at: usize, p: usize, k: usize) -> Shape {
        let mut g = self.turned(l);
        let mut line = vec![
            Cell {
                text: "E".into(),
                cols: 1,
                rows: 1,
                ..Cell::default()
            };
            g.cols.len()
        ];
        for (r, row) in g.cells.iter_mut().enumerate().take(p) {
            for (c, cell) in row
                .iter_mut()
                .enumerate()
                .filter(|(_, cell)| p < r + cell.rows)
            {
                cell.rows += k;
                line[c..c + cell.cols].fill(Cell {
                    merged: true,
                    ..Cell::default()
                });
            }
        }
        let size = g.rows[at];
        g.h += size * k as f64;
        g.rows.splice(p..p, vec![size; k]);
        g.cells.splice(p..p, vec![line; k]);
        g.turned(l)
    }

    /// deleted is the oracle of a delete of k lines along l from line lo,
    /// None where the contract refuses it: a cell deleted while its span
    /// reaches past the deleted lines, or a table left without lines. A
    /// frame smaller than the deleted lines takes the size of the remaining
    /// ones; the tolerance absorbs read's rounding to 0.01 pt.
    fn deleted(&self, l: Line, lo: usize, k: usize) -> Option<Shape> {
        let (mut g, hi) = (self.turned(l), lo + k);
        for (r, row) in g.cells.iter_mut().enumerate().take(hi) {
            for cell in row.iter_mut().filter(|cell| cell.rows > 1) {
                let end = r + cell.rows;
                if r >= lo && end > hi {
                    return None;
                }
                cell.rows -= if r < lo {
                    end.min(hi).saturating_sub(lo)
                } else {
                    0
                };
            }
        }
        g.h -= g.rows.drain(lo..hi).sum::<f64>();
        g.cells.drain(lo..hi);
        if g.h < -0.005 {
            g.h = g.rows.iter().sum();
        }
        (!g.rows.is_empty()).then(|| g.turned(l))
    }

    /// len is the number of lines along l.
    fn len(&self, l: Line) -> usize {
        if l == Rows {
            self.rows.len()
        } else {
            self.cols.len()
        }
    }
}

/// insert is the operation inserting count lines along l beside line n
/// (1-based) of the table at.
fn insert(at: &str, l: Line, n: usize, position: &str, count: usize) -> String {
    op(
        &format!("{l}.insert"),
        &format!("{at}/{l}:{n}"),
        &[
            ("position", position.into()),
            ("count", (count as i64).into()),
        ],
    )
}

/// delete is the operation deleting count lines along l from line n
/// (1-based) of the table at.
fn delete(at: &str, l: Line, n: usize, count: usize) -> String {
    op(
        &format!("{l}.delete"),
        &format!("{at}/{l}:{n}"),
        &[("count", (count as i64).into())],
    )
}

/// insert_after_first inserts a line along l after the first one, leaving
/// count to its default.
fn insert_after_first(at: &str, l: Line) -> String {
    op(
        &format!("{l}.insert"),
        &format!("{at}/{l}:1"),
        &[("position", "after".into())],
    )
}

/// delete_line deletes line n along l, leaving count to its default.
fn delete_line(at: &str, l: Line, n: usize) -> String {
    op(&format!("{l}.delete"), &format!("{at}/{l}:{n}"), &[])
}

/// tables are the tables of the deck at path whose shape read shows, each
/// with the operations that leave it as it is: a row inserted after row 1
/// and deleted.
fn tables(path: &str) -> Result<Vec<(Target, Shape)>> {
    let shape = |(t, o): (Target, std::rc::Rc<Object>)| {
        let ops = format!(
            "{},{}",
            insert_after_first(&t.addr, Rows),
            delete_line(&t.addr, Rows, 2)
        );
        Shape::of(&o).map(|s| (t, Shape { ops, ..s }))
    };
    Ok(objects(path)?.into_iter().filter_map(shape).collect())
}

/// apply applies operations through run with fixed ids: the ids of new rows
/// and columns are fresh, so that two runs would differ.
fn apply(src: &str, dst: &str, ops: &[String]) -> Result<()> {
    let ids = ids::fixed(7, gostd::time::date(2000, 1, 1, 0, 0, 0, 0));
    run_ops(
        src,
        dst,
        ops,
        &Options {
            ids: Some(ids),
            ..Options::default()
        },
    )
    .map(drop)
}

/// vary is a random row or column operation on the table t and the shape it
/// leads to. A delete the contract refuses is not picked.
fn vary(rng: &mut Rand, t: &Target, cur: &Shape) -> Shape {
    let mut pick = |n: usize| rng.int_n(n as i64) as usize;
    for _ in 0..16 {
        let l = if pick(2) == 1 { Columns } else { Rows };
        let n = cur.len(l);
        let (at, k) = (pick(n), 1 + pick(2));
        if pick(2) == 0 && n > k && at + k <= n {
            let Some(g) = cur.deleted(l, at, k) else {
                continue;
            };
            return Shape {
                ops: delete(&t.addr, l, at + 1, k),
                ..g
            };
        }
        let after = pick(2);
        return Shape {
            ops: insert(&t.addr, l, at + 1, ["before", "after"][after], k),
            ..cur.inserted(l, at, at + after, k)
        };
    }
    Shape {
        ops: insert_after_first(&t.addr, Rows),
        ..cur.inserted(Rows, 0, 1, 1)
    }
}

/// shape_laws is the table shape suite.
fn shape_laws(budget: usize) -> Suite<'static, Shape, String> {
    Suite {
        name: "table shape".into(),
        read: Box::new(tables),
        show: Box::new(Shape::show),
        set: Box::new(|_, v| v.ops.clone()),
        vary: Box::new(vary),
        apply: Box::new(apply),
        // Every operation vary picks is one the contract accepts.
        refused: Box::new(|_| false),
        units: pptx_ops_edit::units(),
        owns: Box::new(owns_frame),
        fail: Box::new(|| insert_after_first("slide1/s999999", Rows)),
        undo: Some(Box::new(|rng, t| {
            let (l, k) = if rng.int_n(2) == 0 {
                (Columns, 2)
            } else {
                (Rows, 1)
            };
            (insert(&t.addr, l, 1, "before", k), delete(&t.addr, l, 1, k))
        })),
        sticky: None,
        budget,
    }
}

/// each_table inserts a line after the first and deletes the first, along
/// both axes, on every table: each reads back as the oracle has it and
/// changes nothing but the table, or is refused where the oracle says so. An
/// insert and the delete of what it inserted, in one plan, write nothing.
fn each_table(src: &str, c: &mut Counts) {
    let Ok(all) = tables(src) else { return };
    let doc = laws::private(src);
    let path = &doc.path;
    for (t, v) in &all {
        for l in [Rows, Columns] {
            let at = &t.addr;
            for (name, op, want) in [
                (
                    format!("{l}.insert"),
                    insert_after_first(at, l),
                    Some(v.inserted(l, 0, 1, 1)),
                ),
                (
                    format!("{l}.delete"),
                    delete_line(at, l, 1),
                    v.deleted(l, 0, 1),
                ),
            ] {
                let dir = TempDir::new();
                let dst = dir.file("out.pptx");
                match (apply(path, &dst, &[op]), want) {
                    (Err(e), None) => {
                        c.add(format!("{name} refused: {}", cli::as_errors(&e)[0].code), 1)
                    }
                    (Err(e), Some(_)) => panic!("{src} {at} {name}: {e}"),
                    (Ok(()), None) => {
                        panic!("{src} {at} {name}: applied, the oracle expected a refusal")
                    }
                    (Ok(()), Some(want)) => {
                        let after = tables(&dst).unwrap();
                        let got = after.iter().find(|(x, _)| x == t).unwrap_or_else(|| {
                            panic!("{src} {at} {name}: the table no longer reads")
                        });
                        assert_eq!(got.1.show(), want.show(), "{src} {at} {name}");
                        laws::untargeted(path, &dst, &t.part, &*pptx_ops_edit::units(), &|e| {
                            owns_frame(t, e)
                        })
                        .unwrap_or_else(|e| panic!("{src} {at} {name}: {e}"));
                        c.add(name, 1);
                    }
                }
            }
            let before = laws::snapshot(path);
            apply(
                path,
                path,
                &[insert_after_first(at, l), delete_line(at, l, 2)],
            )
            .unwrap_or_else(|e| panic!("{src} {at} {l} undo pair: {e}"));
            before
                .same(path)
                .unwrap_or_else(|e| panic!("{src} {at} {l} undo pair: {e}"));
            c.add(format!("{l} undo pair"), 1);
        }
    }
}

/// deck runs the table shape laws on the deck at path.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    each_table(path, &mut c);
    c.report("table shape", shape_laws(budget).check(path, seed(path)));
    c
}

/// block is a slide with a 3 by 3 table s3 whose first cell spans two rows
/// and two columns; with repeats its merged cells repeat the spans, as those
/// PowerPoint writes do.
fn block(repeats: bool) -> String {
    let [row_span, grid_span] = if repeats {
        [r#" rowSpan="2""#, r#" gridSpan="2""#]
    } else {
        ["", ""]
    };
    let rows = [
        decks::row(&[
            decks::cell(r#" gridSpan="2" rowSpan="2""#, "Block"),
            decks::empty_cell(&format!(r#"{row_span} hMerge="1""#)),
            decks::cell("", "r1c3"),
        ]),
        decks::row(&[
            decks::empty_cell(&format!(r#"{grid_span} vMerge="1""#)),
            decks::empty_cell(r#" hMerge="1" vMerge="1""#),
            decks::cell("", "r2c3"),
        ]),
        decks::row(&["r3c1", "r3c2", "r3c3"].map(|text| decks::cell("", text))),
    ];
    decks::slide(&[
        decks::shape(2, "Title"),
        decks::table_frame(
            3,
            &format!("{}{}{}", decks::TBL_PR, decks::grid(3), rows.concat()),
        ),
    ])
}

/// two_tables is a slide with the merged fixture's table s3 and a plain 2 by
/// 3 table s4, so that sequencing has two targets.
fn two_tables() -> String {
    let frame = |slide: String| {
        let (_, rest) = slide.split_once("<p:graphicFrame>").unwrap();
        format!(
            "<p:graphicFrame>{}</p:graphicFrame>",
            rest.split_once("</p:graphicFrame>").unwrap().0
        )
    };
    let plain = frame(decks::table_slide(2, 3)).replacen(
        r#"id="3" name="Table 3""#,
        r#"id="4" name="Table 4""#,
        1,
    );
    decks::slide(&[
        decks::shape(2, "Title"),
        frame(decks::merged_table_slide()),
        plain,
    ])
}

/// The shape laws on a table with merged cells, two with a merged block,
/// two tables and a plain table, each with ten series of random operations.
#[test]
fn table_shape() {
    let mut c = Counts::default();
    for (i, slide) in [
        decks::merged_table_slide(),
        block(false),
        two_tables(),
        decks::table_slide(3, 4),
        block(true),
    ]
    .iter()
    .enumerate()
    {
        let path = decks::deck(slide);
        c.merge(deck(&path, 1000));
        for seed in 0..10 {
            let rep = shape_laws(1000).check(&path, seed);
            let ran = [
                rep.identity_plans,
                rep.inverse_ok,
                rep.atomic_plans,
                rep.atomic_stages,
                rep.undo_plans,
            ];
            assert!(
                ran.iter().all(|&n| n > 0) && (rep.sequence_pairs > 0 || i != 2),
                "fixture {i} seed {seed}: {rep:?}"
            );
        }
    }
    c.want(&[
        "row.insert",
        "column.insert",
        "row.delete",
        "column.delete",
        "row undo pair",
        "column undo pair",
    ]);
    c.want(&[
        "row.delete refused: operation_failed",
        "column.delete refused: operation_failed",
    ]);
}
