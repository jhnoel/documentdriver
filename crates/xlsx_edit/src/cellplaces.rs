//! The places of cells written without an r.
use crate::sheet::{ColEdit, PendingCell, RowCache, has_r, slice};
use crate::*;
use std::borrow::Cow;

impl Sheet {
    /// hold_places turns a deletion in edits, one row's cell edits by
    /// column, into an empty <c r> when the next cell the row keeps has no r:
    /// that cell's column is the one after the cell before it, so the place
    /// must stay taken. rc is the row in the base.
    pub(crate) fn hold_places(&self, rc: &RowCache, edits: &mut [ColEdit]) {
        if !edits.iter().any(|e| e.p.del) {
            return;
        }
        let (base, cells) = (self.base_text(), &rc.cells);
        // end is how many of cells are at or before the edit's column;
        // implied says the next kept cell after it has no r.
        let (mut end, mut implied, mut later) = (cells.len(), false, None);
        for e in edits.iter_mut().rev() {
            while end > 0 && cells[end - 1].col > e.col {
                end -= 1;
            }
            if let Some(c) = cells
                .get(end)
                .filter(|c| later.is_none_or(|col| c.col < col))
            {
                implied = !has_r(slice(&base, c.start, c.end));
            }
            later = Some(e.col);
            if !e.p.del {
                implied = !has_r(&e.p.xml);
            } else if implied && end > 0 && cells[end - 1].col == e.col {
                e.p = Cow::Owned(PendingCell {
                    xml: self.empty_cell(rc.num, e.col).into(),
                    ..Default::default()
                });
                implied = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::sheet::tests::open_book;
    use crate::*;

    /// edited returns row 1 of a sheet of that row alone after edit.
    fn edited(row: &str, edit: impl Fn(&Sheet) -> gostd::Result<()>) -> String {
        let content = format!("<sheetData>{row}</sheetData>");
        let s = open_book("", &content, "", "").sheet("S").unwrap();
        edit(&s).unwrap();
        s.flush().unwrap();
        let p = s.part.patch().unwrap();
        p.check().unwrap();
        let text = p.string();
        text[text.find("<row").unwrap()..text.find("</sheetData>").unwrap()].to_string()
    }

    /// Clearing cells of a row whose cells carry no r leaves every other cell
    /// in its own column, and takes no place for a cell that nothing after it
    /// depends on.
    #[test]
    fn clear_keeps_implied_places() {
        const ROW: &str = r#"<row r="1"><c><v>1</v></c><c><v>2</v></c><c><v>3</v></c><c r="F1"><v>6</v></c></row>"#;
        let cases: [(&[i64], bool, &str); 5] = [
            (
                &[1],
                false,
                r#"<c r="A1"/><c><v>2</v></c><c><v>3</v></c><c r="F1"><v>6</v></c>"#,
            ),
            (
                &[1, 2],
                false,
                r#"<c r="B1"/><c><v>3</v></c><c r="F1"><v>6</v></c>"#,
            ),
            (
                &[3],
                false,
                r#"<c><v>1</v></c><c><v>2</v></c><c r="F1"><v>6</v></c>"#,
            ),
            (&[1, 2, 3, 6], false, ""),
            (
                &[1],
                true,
                r#"<c r="A1"/><c s="1"><v>2</v></c><c><v>3</v></c><c r="F1"><v>6</v></c>"#,
            ),
        ];
        for (clear, style, want) in cases {
            let got = edited(ROW, |s| {
                clear.iter().try_for_each(|c| s.clear_cell(1, *c))?;
                if style {
                    s.set_cell_style(1, 2, 1)?;
                }
                Ok(())
            });
            assert_eq!(got, format!(r#"<row r="1">{want}</row>"#), "{clear:?}");
        }
    }

    /// The same holds when the row's own attributes change and the row is
    /// written whole.
    #[test]
    fn clear_keeps_implied_places_in_edited_row() {
        let got = edited(
            r#"<row r="1"><c r="A1"><v>1</v></c><c><v>2</v></c></row>"#,
            |s| {
                s.clear_cell(1, 1)?;
                let ht = AttrEdit {
                    name: "ht".into(),
                    value: "20".into(),
                    remove: false,
                };
                s.set_row_attrs(1, &[ht])
            },
        );
        assert_eq!(
            got,
            r#"<row r="1" ht="20"><c r="A1"/><c><v>2</v></c></row>"#
        );
    }
}
