//! The array and data-table anchors as a plan leaves them.
use crate::*;
use std::collections::VecDeque;
use std::rc::Rc;

/// Anchors are a sheet's array and data-table anchors in row-major order.
/// Every holder shares one list; taking an anchor from either end is
/// cheap.
pub type Anchors = Rc<VecDeque<xlsx_sheet::Anchor>>;

impl Sheet {
    /// Anchors returns the sheet's array and data-table anchors as the
    /// overlay over the base leaves them, in row-major order: an anchor
    /// whose cell an edit cleared or overwrote is gone, one an edit wrote is
    /// there. The list is kept up to date by the edits, so a call costs
    /// nothing. Drop it before the next edit: an edit of an anchor copies a
    /// list that is still held.
    pub fn anchors(&self) -> Anchors {
        self.live.borrow().clone()
    }

    /// anchorEdited keeps the live anchors in step with an edit that made
    /// raw (the empty cell for a deletion) the cell at k. An edit of a cell
    /// that is no anchor before or after costs a binary search; clearing the
    /// anchors of a range in order takes each from the front of the list.
    pub(crate) fn anchor_edited(&self, k: CellKey, raw: &xlsx_sheet::RawCell) {
        let (row, col) = (i64::from(k.row), i64::from(k.col));
        let mut live = self.live.borrow_mut();
        let at = live.binary_search_by_key(&(row, col), |a| (a.row, a.col));
        let (was, now) = (at.ok().map(|i| live[i]), anchor_of(row, col, raw));
        if was == now {
            return;
        }
        self.arrays_edited(was, now);
        match (at, now) {
            (Err(_), None) => {}
            (Ok(i), Some(now)) => Rc::make_mut(&mut live)[i] = now,
            (Err(i), Some(now)) => Rc::make_mut(&mut live).insert(i, now),
            (Ok(i), None) => {
                Rc::make_mut(&mut live).remove(i);
            }
        }
    }
}

/// anchorOf returns the anchor the cell raw at (row, col) is, as the sheet
/// index has it; None for any other cell and for an anchor whose ref does
/// not parse.
fn anchor_of(row: i64, col: i64, raw: &xlsx_sheet::RawCell) -> Option<xlsx_sheet::Anchor> {
    use xlsx_sheet::FormulaType;
    if !raw.f.present || !matches!(raw.f.type_, FormulaType::Array | FormulaType::DataTable) {
        return None;
    }
    Some(xlsx_sheet::Anchor {
        row,
        col,
        ref_: xlsx_formula::parse_area(&raw.f.ref_)?,
        type_: raw.f.type_,
        cm: raw.cm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::tests::open_book;
    use gostd::rand::Rand;
    use std::collections::HashMap;

    /// fresh_anchors reads the anchors of the sheet's current text anew.
    fn fresh_anchors(s: &Sheet) -> Vec<xlsx_sheet::Anchor> {
        xlsx_sheet::scan(&s.text().unwrap(), &Default::default())
            .unwrap()
            .anchors()
    }

    /// random_cell returns the XML of a cell at (row, col): a value, a
    /// formula, an array formula or data table (its ref sometimes
    /// unreadable) or a style alone.
    fn random_cell(r: &mut Rand, row: i64, col: i64) -> String {
        let name = |c| xlsx_formula::column_name(c);
        let at = format!("{}{row}", name(col));
        let to = format!("{}{}", name(col + r.int_n(2)), row + r.int_n(3));
        match r.int_n(7) {
            0 => format!(r#"<c r="{at}"><v>{}</v></c>"#, r.int_n(3)),
            1 => format!(r#"<c r="{at}"><f>1+1</f><v>2</v></c>"#),
            2 => format!(r#"<c r="{at}" s="0"/>"#),
            3 => format!(
                r#"<c r="{at}"><f t="dataTable" ref="{at}:{to}" dt2D="0" dtr="0" r1="A1"/><v>1</v></c>"#
            ),
            4 => format!(r#"<c r="{at}"><f t="array" ref="nowhere">1</f><v>1</v></c>"#),
            5 => format!(r#"<c r="{at}" cm="1"><f t="array" ref="{at}">1</f><v>1</v></c>"#),
            _ => format!(r#"<c r="{at}"><f t="array" ref="{at}:{to}">1</f><v>1</v></c>"#),
        }
    }

    /// After every edit of a random sequence (cells written, deleted,
    /// cleared and given back their first bytes, refused writes, and the
    /// text rewritten) Anchors is what a scan of the sheet's current text
    /// finds, and array_at the first of them that holds a cell. The refs
    /// overlap.
    #[test]
    fn anchors_follow_edits() {
        const ROWS: i64 = 12;
        const COLS: i64 = 4;
        for seed in 0..60 {
            let r = &mut Rand::new_pcg(seed, 1);
            let mut base = HashMap::new();
            let mut data = String::new();
            for row in 1..=ROWS {
                data += &format!(r#"<row r="{row}">"#);
                for col in 1..=COLS {
                    if r.int_n(3) > 0 {
                        let x = random_cell(r, row, col);
                        data += &x;
                        base.insert((row, col), x);
                    }
                }
                data += "</row>";
            }
            let w = open_book("", &format!("<sheetData>{data}</sheetData>"), "", "");
            let s = w.sheet("S").unwrap();
            let ix = s.index().unwrap();
            let first = ix.anchors();
            for step in 0..80 {
                let (row, col) = (1 + r.int_n(ROWS), 1 + r.int_n(COLS));
                let what = r.int_n(20);
                match what {
                    0..5 => s.set_cell(row, col, "").unwrap(),
                    5..8 => s.clear_cell(row, col).unwrap(),
                    8..12 => {
                        let was = base.get(&(row, col)).map_or("", String::as_str);
                        s.set_cell(row, col, was).unwrap();
                    }
                    12 => {
                        let x = r#"<c r="ZZ1"><f t="array" ref="ZZ1:ZZ2">1</f></c>"#;
                        s.set_cell(row, col, x).unwrap_err();
                    }
                    13 => {
                        let text = s.text().unwrap();
                        s.set_text(text).unwrap();
                    }
                    14 => {
                        s.set_text("<worksheet").unwrap_err();
                    }
                    _ => s.set_cell(row, col, &random_cell(r, row, col)).unwrap(),
                }
                let got: Vec<_> = s.anchors().iter().copied().collect();
                assert_eq!(
                    got,
                    fresh_anchors(&s),
                    "seed {seed} step {step}: {what} at {row},{col}"
                );
                for (row, col) in (1..=ROWS + 3).flat_map(|r| (1..=COLS + 2).map(move |c| (r, c))) {
                    let holds = |a: &&xlsx_sheet::Anchor| {
                        let (r1, c1, r2, c2) = a.ref_.bounds();
                        (r1, c1) != (r2, c2) && a.ref_.contains(row, col)
                    };
                    assert_eq!(
                        s.array_at(row, col),
                        got.iter().find(holds).copied(),
                        "seed {seed} step {step}: the array at {row},{col}"
                    );
                }
            }
            assert_eq!(ix.anchors(), first, "seed {seed}: the index's own list");
        }
    }
}
