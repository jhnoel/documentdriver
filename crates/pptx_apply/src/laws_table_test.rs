//! The table cell text laws: text.set at every cell read shows HTML for.
use crate::deck_test as decks;
use crate::laws_shape_text_test::*;
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use laws::{Suite, Target, TempDir};
use ooxml_tree::Node;
use pptx_derive::{PML, child, in_, is};

/// cells are the table cells that show HTML (not merged away, with a text
/// body), addressed as slide3/s17/row:R/cell:C, with that HTML.
fn cells(path: &str) -> Result<Texts> {
    let mut out = Vec::new();
    for (t, o) in objects(path)? {
        let table = o.table.borrow();
        let rows = table
            .iter()
            .flat_map(|t| t.cells.iter().flatten())
            .enumerate();
        for (r, c, cell) in rows.flat_map(|(r, row)| {
            row.iter()
                .enumerate()
                .map(move |(c, cell)| (r + 1, c + 1, cell))
        }) {
            if !cell.merged && cell.has_text {
                out.push((
                    Target {
                        part: t.part.clone(),
                        addr: format!("{}/row:{r}/cell:{c}", t.addr),
                    },
                    cell.html.clone(),
                ));
            }
        }
    }
    Ok(out)
}

/// raw_id is the cNvPr id of an object's element.
fn raw_id(e: Node) -> Option<String> {
    let nv = e
        .elements_seq()
        .find(|&c| in_(c, PML) && c.local().starts_with("nv") && c.local().ends_with("Pr"));
    child(nv, PML, "cNvPr")?.attr("id").map(String::from)
}

/// owns_frame reports whether unit e is the table frame an address names or
/// lies under (slide3/s17~2/row:1/cell:2: the second object with id 17 in
/// document order), whose own bytes a table write changes.
pub(crate) fn owns_frame(t: &Target, e: Node) -> bool {
    if !is(e, PML, "graphicFrame") {
        return false;
    }
    let id = id_of(&t.addr)
        .split('/')
        .next()
        .unwrap_or_default()
        .trim_start_matches('s');
    let (id, nth) = id
        .split_once('~')
        .map_or((id, 1), |(id, n)| (id, n.parse().unwrap()));
    let root = std::iter::successors(Some(e), |n| n.parent())
        .last()
        .unwrap();
    let (mut seen, mut found) = (0, None);
    root.walk(&mut |n| {
        if n.kind() == ooxml_tree::Kind::ElementNode && raw_id(n).as_deref() == Some(id) {
            seen += 1;
            found = (seen == nth).then_some(n).or(found);
        }
        seen < nth
    });
    found == Some(e)
}

/// cell_suite is the text suite of table cells.
fn cell_suite(budget: usize) -> Suite<'static, String, String> {
    text_suite(
        "table cells",
        budget,
        cells,
        owns_frame,
        "slide1/s999999/row:1/cell:1",
    )
}

/// first_cells sets new text in the first cell of each table that shows
/// HTML; it reads back, or is refused as documented.
fn first_cells(path: &str, c: &mut Counts) {
    let Ok(mut firsts) = cells(path) else { return };
    c.add("table cells", firsts.len());
    firsts.dedup_by(|(b, _), (a, _)| a.addr.split("/row:").next() == b.addr.split("/row:").next());
    c.add("tables", firsts.len());
    for (k, (t, _)) in firsts.iter().enumerate() {
        let (want, dir) = (format!("<p>first cell {k}</p>"), TempDir::new());
        let dst = dir.file("first.pptx");
        match run_ops(path, &dst, &[text_set(&t.addr, &want)], &Options::default()) {
            Err(e) if text_refused(&e) => c.add("first cell refused", 1),
            Err(e) => panic!("{path} {}: {e}", t.addr),
            Ok(_) => {
                let after = cells(&dst).unwrap();
                assert!(
                    after.contains(&(t.clone(), want)),
                    "{path} {}: the text does not read back",
                    t.addr
                );
                c.add("first cell set", 1);
            }
        }
    }
}

/// deck runs the table cell laws on the deck at path.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    c.report("table cells", cell_suite(budget).check(path, seed(path)));
    first_cells(path, &mut c);
    c
}

/// The cell laws on a table with merged cells and on a plain 3 by 4 table.
#[test]
fn table_cells() {
    for slide in [decks::merged_table_slide(), decks::table_slide(3, 4)] {
        deck(&decks::deck(&slide), 1000).want(&[
            "table cells identity_plans",
            "table cells inverse_ok",
            "table cells atomic_plans",
            "table cells atomic_stages",
            "table cells sequence_pairs",
            "first cell set",
        ]);
    }
}
