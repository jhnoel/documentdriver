//! The laws of tables as objects: table.add, and object.set of box,
//! object.move and object.delete on a table.
use crate::deck_test as decks;
use crate::laws_set_test::Source;
use crate::laws_shape_text_test::*;
use crate::laws_table_test::owns_frame;
use crate::laws_test::*;
use crate::*;
use gostd::rand::Rand;
use laws::{Suite, Target, TempDir};
use pptx_model::{Object, Table};
use std::rc::Rc;

/// Sized is a table's box and the sizes of its columns and rows as read
/// shows them.
#[derive(Clone, Debug, PartialEq)]
struct Sized {
    box_: [f64; 4],
    cols: Vec<f64>,
    rows: Vec<f64>,
}

impl Sized {
    /// of is the size of a table read shows whole, its lengths in points,
    /// None for another object. A table in a group is left out: its box is
    /// in the slide's coordinates and its columns in the group's.
    fn of(o: &Object) -> Option<Sized> {
        let table = o.table.borrow();
        let Table {
            cols: Some(cols),
            rows: Some(rows),
            cells: Some(_),
        } = &**table.as_ref()?
        else {
            return None;
        };
        let (on_slide, stored) = (o.box_.as_ref()?, o.stored.as_ref()?);
        let same = on_slide.w == stored.w && on_slide.h == stored.h;
        let pt = |v: &f64| (v / 127.0).round() / 100.0;
        (same && stored.w > 0.0 && stored.h > 0.0).then(|| Sized {
            box_: [on_slide.x, on_slide.y, on_slide.w, on_slide.h].map(|v| pt(&v)),
            cols: cols.iter().map(pt).collect(),
            rows: rows.iter().map(pt).collect(),
        })
    }

    /// set is the object.set that gives the table at an address this box.
    fn set(&self, at: &str) -> String {
        op(
            "object.set",
            at,
            &[("box", raw(format!("{:?}", self.box_)))],
        )
    }
}

/// tables are the tables of the deck at path that Sized can hold.
fn tables(path: &str) -> gostd::Result<Vec<(Target, Sized)>> {
    let sized = |(t, o): (Target, Rc<Object>)| Sized::of(&o).map(|s| (t, s));
    Ok(objects(path)?.into_iter().filter_map(sized).collect())
}

/// box_suite is the law suite of a table's box, set through object.set and
/// undone through object.move.
fn box_suite(budget: usize) -> Suite<'static, Sized, String> {
    Suite {
        name: "table box".into(),
        read: Box::new(tables),
        show: Box::new(|v| format!("{:?}", v.box_)),
        set: Box::new(|t, v| v.set(&t.addr)),
        vary: Box::new(|rng: &mut Rand, _, cur| {
            let mut want = cur.clone();
            for v in &mut want.box_ {
                *v = ((*v * 100.0).round() + (rng.int_n(9000) + 1) as f64) / 100.0;
            }
            want
        }),
        apply: Box::new(apply_plan),
        refused: Box::new(inexpressible),
        units: pptx_ops_edit::units(),
        owns: Box::new(owns_frame),
        fail: Box::new(failing),
        undo: Some(Box::new(|rng, t| {
            let dx = (rng.int_n(2000) - 1000) as f64 / 100.0;
            let to = |dx: f64| op("object.move", &t.addr, &[("dx", dx.into())]);
            (to(dx), to(-dx))
        })),
        sticky: None,
        budget,
    }
}

/// in_proportion fails unless now are the lines was scaled so that they fill
/// size, each within the hundredth of a point read rounds to.
fn in_proportion(was: &[f64], now: &[f64], size: f64) {
    let sum: f64 = was.iter().sum();
    assert_eq!(was.len(), now.len());
    for (a, b) in was.iter().zip(now) {
        let want = if sum > 0.0 {
            a * size / sum
        } else {
            size / was.len() as f64
        };
        let slack = 0.011 + size / sum.max(1.0) * 0.01 * (1.0 + was.len() as f64);
        assert!((b - want).abs() <= slack, "{was:?} to {size}: {now:?}");
    }
}

/// each_table sizes every table along one side, along both, copies it,
/// reorders it and deletes it: its lines follow the side that changed, the
/// other side's stay, its copy reads as it does, and nothing else on the
/// slide changes.
fn each_table(src: &Source, c: &mut Counts) {
    let dir = TempDir::new();
    let dst = dir.file("out.pptx");
    for (t, v) in tables(&src.path).unwrap() {
        let at = &t.addr;
        for (name, dw, dh) in [
            ("wide", 40.0, 0.0),
            ("high", 0.0, 30.0),
            ("both", 40.0, 30.0),
        ] {
            let mut want = v.clone();
            want.box_[2] = ((want.box_[2] + dw) * 100.0).round() / 100.0;
            want.box_[3] = ((want.box_[3] + dh) * 100.0).round() / 100.0;
            match apply_plan(&src.path, &dst, &[want.set(at)]) {
                Err(e) if inexpressible(&e) => continue,
                r => r.unwrap_or_else(|e| panic!("{} {at} {name}: {e}", src.path)),
            }
            src.untargeted(&dst, slide_of(at), &[at]);
            let after = tables(&dst).unwrap();
            let got = &after.iter().find(|(x, _)| x == &t).unwrap().1;
            assert_eq!(got.box_, want.box_, "{} {at} {name}", src.path);
            for (d, side, was, now) in [(dw, 2, &v.cols, &got.cols), (dh, 3, &v.rows, &got.rows)] {
                if d == 0.0 {
                    assert_eq!(was, now, "{} {at} {name}", src.path);
                } else {
                    in_proportion(was, now, want.box_[side]);
                }
            }
            c.add(format!("table {name}"), 1);
        }
        let copy = op("object.duplicate", at, &[("dx", 7.into())]);
        apply_plan(&src.path, &dst, &[copy])
            .unwrap_or_else(|e| panic!("{} {at} duplicate: {e}", src.path));
        src.untargeted(&dst, slide_of(at), &[]);
        let (_, copy) = added(src, &dst, slide_of(at));
        let was = src.slide(slide_of(at)).model[at].clone();
        assert_eq!(html_of(&copy), html_of(&was), "{} {at}", src.path);
        let mut moved = v.clone();
        moved.box_[0] = Sized::of(&copy).unwrap().box_[0];
        assert!((moved.box_[0] - v.box_[0] - 7.0).abs() < 0.011);
        assert_eq!(Sized::of(&copy), Some(moved), "{} {at}", src.path);
        c.add("table duplicate", 1);
        for to in ["back", "front"] {
            apply_plan(
                &src.path,
                &dst,
                &[op("object.reorder", at, &[("to", to.into())])],
            )
            .unwrap_or_else(|e| panic!("{} {at} {to}: {e}", src.path));
            src.untargeted(&dst, slide_of(at), &[]);
            c.add("table reorder", 1);
        }
        apply_plan(&src.path, &dst, &[op("object.delete", at, &[])])
            .unwrap_or_else(|e| panic!("{} {at} delete: {e}", src.path));
        src.untargeted(&dst, slide_of(at), &[at]);
        c.add("table delete", 1);
    }
}

/// CELLS are the cells of the table the laws add; the second row is short.
const CELLS: &str = r#"[["Region","<b>Growth</b>"],["North"],["","<p>one</p><p>two</p>"]]"#;

/// add is a table.add to slide with the alias t.
fn add(slide: &str, fields: &str) -> String {
    format!(r#"{{"op":"table.add","at":"{slide}","as":"t","box":[40,50,301,100],{fields}}}"#)
}

/// added is the table on slide in dst that src did not have.
fn added(src: &Source, dst: &str, slide: &str) -> (Target, Rc<Object>) {
    let old = &src.slide(slide).model;
    let mut new = objects(dst).unwrap();
    new.retain(|(t, _)| slide_of(&t.addr) == slide && !old.contains_key(&t.addr));
    assert_eq!(new.len(), 1, "{} {slide}: one new object", src.path);
    new.remove(0)
}

/// html_of are the cells of a table as read shows them.
fn html_of(o: &Object) -> Vec<Vec<String>> {
    let table = o.table.borrow();
    let cells = table.as_ref().unwrap().cells.as_ref().unwrap();
    let html = |row: &Vec<pptx_model::ModelCell>| row.iter().map(|c| c.html.clone()).collect();
    cells.iter().map(html).collect()
}

/// each_slide adds a table to the slide: it reads back and nothing else
/// changes; every later operation of the same plan reaches it; deleted in
/// the same plan it leaves nothing, and a plan that fails after it writes
/// nothing.
fn each_slide(src: &Source, slide: &str, c: &mut Counts) {
    let dir = TempDir::new();
    let dst = dir.file("out.pptx");
    let cells = add(slide, &format!(r#""cells":{CELLS}"#));
    let run = |ops: &[String]| {
        apply_plan(&src.path, &dst, ops).unwrap_or_else(|e| panic!("{} {slide}: {e}", src.path));
        src.untargeted(&dst, slide, &[]);
        let (t, o) = added(src, &dst, slide);
        (t, Sized::of(&o).unwrap(), html_of(&o))
    };
    let (_, size, html) = run(std::slice::from_ref(&cells));
    let e = "<p></p>";
    let want = [
        ["<p>Region</p>", "<p><b>Growth</b></p>"],
        ["<p>North</p>", e],
        [e, "<p>one</p><p>two</p>"],
    ];
    assert_eq!(html, want, "{} {slide}", src.path);
    assert_eq!(size.box_, [40.0, 50.0, 301.0, 100.0]);
    assert_eq!(size.cols, [150.5, 150.5]);
    c.add("table.add", 1);

    let (_, size, html) = run(&[
        add(slide, r#""rows":2,"columns":2,"column_widths":[100,201]"#),
        op("object.set", "$t", &[("box", raw("[40,50,602,100]"))]),
        op("object.move", "$t", &[("dy", 5.into())]),
        op("row.insert", "$t/row:2", &[("position", "after".into())]),
        op("column.delete", "$t/column:1", &[]),
        text_set("$t/row:3/cell:1", "<p>last</p>"),
    ]);
    assert_eq!(html, [[e], [e], ["<p>last</p>"]], "{} {slide}", src.path);
    assert_eq!(size.box_, [40.0, 55.0, 402.0, 150.0]);
    c.add("table.add and edits", 1);

    let before = laws::snapshot(&src.path);
    let gone = [cells.clone(), op("object.delete", "$t", &[])];
    apply_plan(&src.path, &src.path, &gone).unwrap();
    before.same(&src.path).unwrap();
    apply_plan(&src.path, &src.path, &[cells, failing()]).unwrap_err();
    before.same(&src.path).unwrap();
    c.add("table.add undone", 1);
}

/// deck runs the laws of tables on the deck at path.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    let doc = laws::private(path);
    let Ok(src) = Source::of(&doc.path) else {
        c.add("unreadable", 1);
        return c;
    };
    each_table(&src, &mut c);
    if let Some(s) = src.slides.first() {
        each_slide(&src, &s.name, &mut c);
    }
    c.report("table box", box_suite(budget).check(path, seed(path)));
    c
}

/// The laws on a plain table, one with merged cells and a deck without one.
#[test]
fn table_objects() {
    let mut c = Counts::default();
    for slide in [
        decks::table_slide(3, 4),
        // A frame that is not as high as its rows, and not on read's grid.
        decks::table_slide(3, 4).replace("1112520", "1000001"),
        decks::merged_table_slide(),
        decks::many_shapes(3),
    ] {
        c.merge(deck(&decks::deck(&slide), 100));
    }
    c.want(&[
        "table wide",
        "table high",
        "table both",
        "table delete",
        "table.add",
        "table.add and edits",
        "table.add undone",
        "table box inverse_ok",
        "table box identity_plans",
        "table box atomic_plans",
        "table box undo_plans",
    ]);
}

/// A plan of a table.add that breaks a rule, and where and what it says.
#[test]
fn table_add_faults() {
    let path = decks::deck(&decks::table_slide(2, 2));
    let bad = r#"{"op":"table.add","at":"slide1""#;
    let boxed = format!(r#"{bad},"box":[0,0,90,60]"#);
    for (plan, at, says) in [
        (format!("{bad},\"cells\":[[\"a\"]]"), "box", "missing field"),
        (boxed.clone(), "cells", "missing field"),
        (format!(r#"{boxed},"rows":2"#), "columns", "missing field"),
        (
            format!(r#"{boxed},"rows":0,"columns":1"#),
            "rows",
            "not from 1 to 100",
        ),
        (
            format!(r#"{boxed},"rows":1,"columns":101"#),
            "columns",
            "not from 1 to 100",
        ),
        (format!(r#"{boxed},"cells":[]"#), "cells", "at least"),
        (format!(r#"{boxed},"cells":[[]]"#), "cells", "at least"),
        (
            format!(r#"{boxed},"cells":[["a"]],"rows":2"#),
            "rows",
            "cells has 1",
        ),
        (
            format!(r#"{boxed},"cells":[["a"],["b","c"]],"columns":1"#),
            "columns",
            "cells has 2",
        ),
        (
            format!(r#"{boxed},"cells":[["a"],["b","<x>c</x>"]]"#),
            "cells[1][1]<x>",
            "<x>",
        ),
        (
            format!(r#"{boxed},"cells":[["a","b"]],"column_widths":[90]"#),
            "column_widths",
            "1 widths for 2",
        ),
        (
            format!(r#"{boxed},"cells":[["a","b"]],"column_widths":[90,0]"#),
            "column_widths[1]",
            "more than 0",
        ),
        (
            format!(r#"{bad},"box":[0,0,0,60],"cells":[["a"]]"#),
            "box",
            "more than 0",
        ),
        (
            r#"{"op":"table.add","at":"slide1/s2","box":[0,0,90,60],"cells":[["a"]]"#.into(),
            "at",
            "added to a slide",
        ),
        (
            r#"{"op":"object.set","at":"slide1/s3","box":[0,0,90,60],"name":"x""#.into(),
            "name",
            "only box",
        ),
        (
            r#"{"op":"object.set","at":"slide1/s3","rot":5"#.into(),
            "rot",
            "only box",
        ),
        (
            r#"{"op":"object.set","at":"slide1/s3","html":"x""#.into(),
            "html",
            "text.set",
        ),
        (
            r#"{"op":"object.set","at":"slide1/s3","box":[0,0,90,0]"#.into(),
            "box",
            "more than 0",
        ),
    ] {
        let opt = Options {
            dry_run: true,
            ..Options::default()
        };
        let err = run_ops(&path, &path, &[format!("{plan}}}")], &opt)
            .err()
            .unwrap_or_else(|| panic!("{plan}: applied"));
        let e = &cli::as_errors(&err)[0];
        assert_eq!(e.path, format!("ops[0].{at}"), "{plan}: {}", e.message);
        assert!(e.message.contains(says), "{plan}: {}", e.message);
    }
}
