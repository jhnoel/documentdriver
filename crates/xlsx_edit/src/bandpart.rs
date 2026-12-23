//! The part of a worksheet that holds a few of its rows.
use crate::sheet::{has_r, slice};
use crate::*;

impl Sheet {
    /// band_part returns a worksheet that holds of the base's rows only
    /// r1..r2, with the base's own root and sheetData tags, so that a scan of
    /// a few rows reads their bytes and not the whole part. It is None when
    /// the rows are more than a quarter of the base (a scan of the base then
    /// copies nothing), the first of them has no r (its number depends on the
    /// row before it) or they are not in the sheetData of the layout, the
    /// first of a sheet that has several. A band without rows is "".
    pub(crate) fn band_part(&self, r1: i64, r2: i64) -> Option<String> {
        let (ix, lay, base) = (self.base_index(), self.layout(), self.base_text());
        let (i, j) = (find_row(&ix, r1).0, find_row(&ix, r2 + 1).0);
        if i >= j {
            return Some(String::new());
        }
        let from = ix.row(i).2;
        let to = if j < ix.rows() {
            ix.row(j).2
        } else {
            lay.sd_inner_end
        };
        if from < lay.sd_inner || to < from || to > lay.sd_inner_end {
            return None;
        }
        let rows = slice(&base, from, to);
        if rows.len() > base.len() / 4 || !has_r(rows) {
            return None;
        }
        let sd = &lay.children[lay.sd as usize];
        Some(
            [
                slice(&base, 0, lay.content_start),
                slice(&base, sd.start, lay.sd_inner),
                rows,
                slice(&base, lay.sd_inner_end, sd.end),
                &base[lay.content_end as usize..],
            ]
            .concat(),
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::sheet::tests::open_book;

    /// band_rows is rows 1 to 60 without row 40, some without an r, with
    /// cells without an r and comments between them.
    fn band_rows() -> String {
        let row = |r: i64| {
            let num = if r % 7 != 0 || r == 42 {
                format!(r#" r="{r}""#)
            } else {
                String::new()
            };
            format!(
                r#"<row{num}><c><v>{r}</v></c><c t="str"><f>A1</f><v>x&amp;{r}</v></c><c r="E{r}" s="1"/></row> <!-- {r} -->"#
            )
        };
        (1..=60).filter(|r| *r != 40).map(row).collect()
    }

    /// Each over any rows gives the cells that each over the whole sheet
    /// gives in them, edits included, whether it reads the band's rows alone
    /// or the sheet.
    #[test]
    fn each_band() {
        let content = format!("<sheetData>{}</sheetData>", band_rows());
        let s = open_book("", &content, "", "").sheet("S").unwrap();
        s.clear_cell(3, 1).unwrap();
        for (row, col, at) in [(9, 3, "C9"), (40, 2, "B40"), (70, 1, "A70")] {
            s.set_cell(row, col, &format!(r#"<c r="{at}"><v>9</v></c>"#))
                .unwrap();
        }
        let each = |r1, c1, r2, c2| {
            let mut out = Vec::new();
            s.each(r1, c1, r2, c2, &mut |c| {
                out.push(c.clone());
                Ok(())
            })
            .unwrap();
            out
        };
        let all = each(1, 1, 100, 20);
        assert_eq!(all.len(), 59 * 3 + 2);
        let mut alone = 0;
        for r1 in 1..=72 {
            for n in [0, 1, 5] {
                for (c1, c2) in [(1, 20), (2, 3)] {
                    let mut want = all.clone();
                    want.retain(|c| (r1..=r1 + n).contains(&c.row) && (c1..=c2).contains(&c.col));
                    assert_eq!(
                        each(r1, c1, r1 + n, c2),
                        want,
                        "rows {r1} to {}, columns {c1} to {c2}",
                        r1 + n
                    );
                }
                alone += usize::from(s.band_part(r1, r1 + n).is_some_and(|p| !p.is_empty()));
            }
        }
        assert!(alone >= 100, "only {alone} bands were read alone");
    }

    /// The rows of a sheet whose first sheetData is empty are read from the
    /// second, whichever are asked for.
    #[test]
    fn each_band_after_an_empty_sheet_data() {
        for first in ["<sheetData/>", "<sheetData></sheetData>"] {
            let content = format!("{first}<sheetData>{}</sheetData>", band_rows());
            let s = open_book("", &content, "", "").sheet("S").unwrap();
            for r in (1..=60).filter(|r| *r != 40) {
                let mut n = 0;
                s.each(r, 1, r, 20, &mut |_| {
                    n += 1;
                    Ok(())
                })
                .unwrap();
                assert_eq!(n, 3, "{first}: row {r}");
            }
        }
    }
}
