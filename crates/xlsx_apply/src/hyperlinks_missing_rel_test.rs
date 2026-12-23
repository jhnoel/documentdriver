//! Links whose relationship the sheet does not have.
use crate::laws_hyperlinks_test::hl_book;
use crate::laws_test::*;
use xlsx_ops::{RangeDeleteHyperlink, at_range};

/// Deleting links, one of them with a relationship the sheet does not have,
/// takes the relationships of the others.
#[test]
fn hyperlinks_delete_missing_rel() {
    let mut b = hl_book();
    b.sheets[0].tail = b.sheets[0].tail.replace("\"rIdL1\"", "\"rIdGone\"");
    let op = law_op(RangeDeleteHyperlink {
        at: at_range("Budget!A1:A5"),
    });
    let after = book_run(&b, &[op]).unwrap();
    let rels = &after["/xl/worksheets/_rels/sheet1.xml.rels"];
    assert!(
        !rels.contains("\"rIdL2\"") && rels.contains("\"rIdL3\""),
        "relationships\n{rels}"
    );
}
