//! Comments move with their cells when rows or columns are inserted or
//! deleted.
//!
//! A comment's box moves as far as its cell and keeps its size. What Excel
//! does with a box that only spans the point of the edit, whose cell stays,
//! is not confirmed: here such a box stays as it is.
use crate::laws_comments_test::{cm_book, cm_note, cm_vml, comments_suite};
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use gostd::rand::Rand;
use std::collections::BTreeMap;
use xlsx_ops::{ColumnDelete, ColumnInsert, Position, RowDelete, RowInsert, at_cols, at_rows};

/// rows_in inserts count rows before row at.
fn rows_in(sheet: &str, at: i64, count: i64) -> LawOp {
    law_op(RowInsert {
        at: at_rows(&format!("{sheet}!{at}:{at}")),
        position: Position(xlsx_ops::BEFORE.into()),
        count: Some(count),
    })
}

/// rows_out deletes the rows of at.
fn rows_out(at: &str) -> LawOp {
    law_op(RowDelete { at: at_rows(at) })
}

/// all are the attribute or element texts that stand between open and close
/// in text.
fn all<'a>(text: &'a str, open: &str, close: &str) -> Vec<&'a str> {
    text.split(open)
        .skip(1)
        .map(|rest| rest.split(close).next().unwrap_or_default().trim())
        .collect()
}

/// places are the refs of the comments part, and the rows, columns and
/// anchors of the drawing.
fn places(after: &BTreeMap<String, String>, n: usize) -> [Vec<&str>; 4] {
    let comments = &after[&format!("/xl/comments{n}.xml")];
    let drawing = &after[&format!("/xl/drawings/vmlDrawing{n}.vml")];
    [
        all(comments, "<comment ref=\"", "\""),
        all(drawing, "<x:Row>", "<"),
        all(drawing, "<x:Column>", "<"),
        all(drawing, "<x:Anchor>", "<"),
    ]
}

/// The comment, its box and its thread follow the cell, by rows and by
/// columns; what is before the point stays.
#[test]
fn comments_follow_their_cells() {
    let still = "1, 15, 0, 2, 3, 15, 4, 5";
    let thread = "/xl/threadedComments/threadedComment1.xml";
    let refs = |after: &BTreeMap<String, String>| {
        all(&after[thread], "<threadedComment ref=\"", "\"").join(" ")
    };
    let after = book_run(&cm_book(), &[rows_in("Thread", 3, 2)]).unwrap();
    let want = [
        vec!["B2", "D6"],
        vec!["1", "5"],
        vec!["1", "3"],
        vec![still, "1, 15, 2, 2, 3, 15, 6, 5"],
    ];
    assert_eq!(places(&after, 2), want);
    assert_eq!(refs(&after), "B2 B2");
    let column = law_op(ColumnInsert {
        at: at_cols("Thread!A:A"),
        position: Position(xlsx_ops::AFTER.into()),
        ..Default::default()
    });
    let after = book_run(&cm_book(), &[column]).unwrap();
    let want = [
        vec!["C2", "E4"],
        vec!["1", "3"],
        vec!["2", "4"],
        vec!["2, 15, 0, 2, 4, 15, 4, 5"; 2],
    ];
    assert_eq!(places(&after, 2), want);
    assert_eq!(refs(&after), "C2 C2");
    // A box stays on the sheet when its cell moves further than it can.
    let after = book_run(&cm_book(), &[rows_out("Thread!1:1")]).unwrap();
    let want = [
        vec!["B1", "D3"],
        vec!["0", "2"],
        vec!["1", "3"],
        vec![still; 2],
    ];
    assert_eq!(places(&after, 2), want);
}

/// A deleted cell takes its comment along, with the box and the whole
/// thread; the last one takes the parts.
#[test]
fn comments_go_with_their_cells() {
    let after = book_run(&cm_book(), &[rows_out("Thread!2:2")]).unwrap();
    let want = [
        vec!["D3"],
        vec!["2"],
        vec!["3"],
        vec!["1, 15, 0, 2, 3, 15, 4, 5"],
    ];
    assert_eq!(places(&after, 2), want);
    let left = |after: &BTreeMap<String, String>, part: &str| after.contains_key(part);
    assert!(!left(&after, "/xl/threadedComments/threadedComment1.xml"));
    let rels = "/xl/worksheets/_rels/sheet3.xml.rels";
    assert!(!after[rels].contains("rIdT1") && after[rels].contains("rIdC2"));

    let column = law_op(ColumnDelete {
        at: at_cols("Thread!B:D"),
    });
    let after = book_run(&cm_book(), &[column]).unwrap();
    assert!(!left(&after, "/xl/comments2.xml") && !left(&after, "/xl/drawings/vmlDrawing2.vml"));
    assert!(!after["/xl/worksheets/sheet3.xml"].contains("legacyDrawing"));

    // The author only the deleted comment names goes; an earlier one stays,
    // as no authorId may shift.
    let mut b = cm_book();
    b.parts[1].body = cm_vml(1, &(cm_note(1025, 0, 0) + &cm_note(1026, 2, 2)));
    let authors = |op| {
        all(
            &book_run(&b, &[op]).unwrap()["/xl/comments1.xml"],
            "<author>",
            "<",
        )
        .join(" ")
    };
    assert_eq!(authors(rows_out("Budget!3:3")), "Ada");
    assert_eq!(authors(rows_out("Budget!1:1")), "Ada Bob");
}

/// Refused, as nothing can be moved safely: a form control the edit reaches,
/// parts of two sheets, a drawing that cannot be read, a comment past the
/// sheet's edge.
#[test]
fn comments_that_cannot_move() {
    let two = |book: &Book, parts: std::ops::Range<usize>| {
        let mut b = book.clone();
        b.sheets[1].rels = b.sheets[2].rels[parts].to_vec();
        b
    };
    let mut torn = cm_book();
    torn.parts[3].body = torn.parts[3].body.replace("<x:Row>3", "<x:Row>x");
    let mut edge = cm_book();
    edge.sheets[2].dimension.clear();
    let failed = cli::CODE_OPERATION_FAILED;
    let unreadable = cli::CODE_UNREADABLE_TARGET;
    for (name, book, op, code, detail) in [
        (
            "control",
            &cm_book(),
            rows_in("Budget", 1, 1),
            failed,
            "a VML drawing on Budget",
        ),
        (
            "edge",
            &edge,
            rows_in("Thread", 3, 1_048_573),
            failed,
            "the comment at Thread!D4 would leave the sheet",
        ),
        (
            "threads",
            &two(&cm_book(), 0..1),
            rows_in("Thread", 1, 1),
            unreadable,
            "belongs to another sheet",
        ),
        (
            "comments",
            &two(&cm_book(), 1..2),
            rows_in("Thread", 1, 1),
            unreadable,
            "belongs to another sheet",
        ),
        (
            "drawing",
            &two(&cm_book(), 2..3),
            rows_in("Thread", 1, 1),
            unreadable,
            "belongs to another sheet",
        ),
        ("torn", &torn, rows_in("Thread", 1, 1), unreadable, ""),
    ] {
        let err = book_run(book, &[op]).expect_err(name);
        let e = refusal(&err).expect(name);
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            (code, "ops[0].at"),
            "{name}"
        );
        assert!(e.detail.contains(detail), "{name}: {e:?}");
    }
    // An edit after all of them needs none of it.
    for book in [&cm_book(), &two(&cm_book(), 0..3)] {
        book_run(book, &[rows_in("Thread", 50, 1)]).unwrap();
    }
}

/// The comments suite, with rows inserted above every comment and deleted
/// again as the undo pair: the comments, boxes and threads are as before,
/// byte for byte.
#[test]
fn laws_comments_moved() {
    let mut suite = comments_suite();
    suite.undo = Some(Box::new(|rng, t| {
        let sheet = xlsx_ops::at_cell(&t.addr).sheet;
        let n = rng.int_n(5) + 1;
        (rows_in(&sheet, 1, n), rows_out(&format!("{sheet}!1:{n}")))
    }));
    let mut b = cm_book();
    b.parts[1].body = cm_vml(1, &(cm_note(1025, 0, 0) + &cm_note(1026, 2, 2)));
    let rep = check_books(&suite, &[b], 52);
    assert!(rep.undo_plans >= 3 && rep.undo_refused == 0, "{rep:?}");
}

/// Damaged comments, boxes and threads give an error or a workbook whose
/// comments read, never a crash.
#[test]
fn damaged_comments_do_not_crash() {
    let mut rng = Rand::new_pcg(7, 7);
    let mut written = 0;
    for _ in 0..400 {
        let mut b = cm_book();
        let part = &mut b.parts[rng.int_n(3) as usize + 2].body;
        for _ in 0..=rng.int_n(3) {
            let marks: Vec<usize> = part
                .match_indices(|c: char| c.is_ascii_digit() || "<>\",/=".contains(c))
                .map(|(i, _)| i)
                .collect();
            let i = marks[rng.int_n(marks.len() as i64) as usize];
            let with = [
                "",
                "9",
                "-",
                "99999999999999999999",
                "<",
                ">",
                "\"",
                ",",
                "&#48;",
                " ",
            ];
            part.replace_range(i..=i, with[rng.int_n(with.len() as i64) as usize]);
        }
        let op = match rng.int_n(3) {
            0 => rows_in("Thread", 2, 3),
            1 => rows_out("Thread!1:2"),
            _ => law_op(ColumnDelete {
                at: at_cols("Thread!A:B"),
            }),
        };
        match book_run(&b, &[op]) {
            Ok(_) => written += 1,
            Err(err) => {
                let code = refusal(&err).expect("a contract error").code;
                assert_ne!(code, cli::CODE_INTERNAL, "{err}");
            }
        }
    }
    assert!((50..400).contains(&written), "{written} written");
}

/// commented is a sheet with n comments, one in each row.
fn commented(n: usize) -> Book {
    let mut b = cm_book();
    b.sheets.truncate(1);
    b.sheets[0] = Sheet {
        dimension: String::new(),
        ..b.sheets[0].clone()
    };
    b.parts.truncate(2);
    b.rels.clear();
    let list: String = (1..=n)
        .map(|r| format!(r#"<comment ref="B{r}" authorId="0"><text><t>c{r}</t></text></comment>"#))
        .collect();
    let body = &b.parts[0].body;
    let (head, _) = body.split_once("<commentList>").unwrap();
    b.parts[0].body = format!("{head}<commentList>{list}</commentList></comments>");
    let notes: String = (0..n)
        .map(|r| cm_note(1025 + r as i64, r as i64, 1))
        .collect();
    b.parts[1].body = cm_vml(1, &notes);
    b
}

/// Moving comments costs at most linearly more on more of them.
#[test]
fn scaling_comments_move() {
    let setup: laws::Setup = &|n| {
        crate::scaling_test::dry_run(
            move || commented(n * 10),
            vec![
                Box::new(RowInsert {
                    at: at_rows("Budget!2:2"),
                    position: Position(xlsx_ops::BEFORE.into()),
                    ..Default::default()
                }),
                Box::new(RowDelete {
                    at: at_rows("Budget!5:40"),
                }),
            ],
        )
    };
    let test = "comments_move_test::scaling_comments_move";
    crate::scaling_test::scales(test, "comments moved by rows", setup);
    crate::scaling_test::time_scales(test, "comments moved by rows", setup);
}
