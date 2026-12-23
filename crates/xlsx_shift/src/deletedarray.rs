use crate::*;
use gostd::{Error, Result};
use ooxml_xmlscan::{Kind, Token};

impl SdW<'_> {
    /// deletedCell refuses the edit when the cell at t, which it deletes,
    /// anchors an array formula or a data table that reaches past the
    /// deleted rows or columns: the cells that stay would lose their
    /// formula. An anchor whose ref cannot be read goes with its cell.
    pub(crate) fn deleted_cell(&self, t: Token) -> Result<()> {
        if t.kind == Kind::EmptyTag {
            return Ok(());
        }
        match sd_array_cell(self.xml, t, self.e, self.is_row) {
            Ok(SdArray::Cut { ref_, data_table }) => Err(self.cut_array(&ref_, data_table)),
            _ => Ok(()),
        }
    }

    /// cutArray is the refusal of an edit that cuts the array formula or
    /// data table that fills ref.
    pub(crate) fn cut_array(&self, ref_: &str, data_table: bool) -> Error {
        let kind = if data_table {
            "a data table"
        } else {
            "a multi-cell array formula"
        };
        Error::of(Refused {
            construct: format!("{kind} at {}!{ref_}", self.e.sheet),
            ..Refused::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_formula::EditKind::*;
    use xlsx_formula::{Edit, EditKind, Sheets};

    fn run(src: &str, kind: EditKind, at: i64, count: i64) -> std::result::Result<String, String> {
        let sh = Sheets {
            own: "Budget".into(),
            order: vec!["Budget".into()],
        };
        let e = Edit {
            sheet: "Budget".into(),
            kind,
            at,
            count,
        };
        sheet_data(src, &sh, &e)
            .map(|(out, _)| out)
            .map_err(|err| err.with_as(|r: &Refused| r.construct.clone()).unwrap())
    }

    // A delete that takes the first cell of an array formula or data table
    // and leaves others is refused; one that takes the whole range removes
    // it.
    #[test]
    fn deleted_anchor() {
        let rows = r#"<sheetData><row r="3"><c r="A3"><f t="array" ref="A3:B4">D1:E2*2</f><v>2</v></c><c r="B3"><v>4</v></c></row><row r="4"><c r="A4"><v>6</v></c><c r="B4"><v>8</v></c></row></sheetData>"#;
        let table = r#"<sheetData><row r="3"><c r="A3"><f t="dataTable" ref="A3:B4" dt2D="1" dtr="1" r1="D1" r2="D2"/><v>2</v></c></row></sheetData>"#;
        for (kind, at) in [(DeleteRows, 3), (DeleteCols, 1)] {
            for (src, construct) in [
                (rows, "a multi-cell array formula at Budget!A3:B4"),
                (table, "a data table at Budget!A3:B4"),
            ] {
                assert_eq!(run(src, kind, at, 1).unwrap_err(), construct);
                assert!(!run(src, kind, at, 2).unwrap().contains("<f"));
            }
        }
    }

    // A data table's input cells move with an edit, and an edit that
    // deletes one is refused.
    #[test]
    fn data_table_input() {
        let src = |r: i64, input: &str| {
            format!(
                r#"<sheetData><row r="{r}"><c r="C{r}"><f t="dataTable" ref="C{r}" r1="{input}"/></c></row></sheetData>"#
            )
        };
        assert_eq!(run(&src(5, "A3"), DeleteRows, 2, 1), Ok(src(4, "A2")));
        assert_eq!(
            run(&src(5, "A3"), DeleteRows, 3, 1),
            Err("a data table's input cell at Budget!A3".into())
        );
    }
}
