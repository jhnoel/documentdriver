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
