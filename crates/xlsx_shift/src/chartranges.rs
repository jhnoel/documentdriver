use crate::*;
use gostd::Result;

/// guardCharts refuses e when a chart or chartEx part of the workbook, on
/// whichever sheet it is drawn, holds a range the edit moves (ChartRange):
/// the tool does not rewrite charts. The refusal names the range and its
/// part. A chart that does not mention the sheet is not read further, one
/// that cannot be read is a defect of the input the edit leaves as it is
/// (contract §10), and a package whose content types cannot be read has no
/// chart.
pub(crate) fn guard_charts(ws: &xlsx_edit::Workspace, e: &xlsx_formula::Edit) -> Result<()> {
    let pkg = ws.package();
    let Ok(ct) = pkg.content_types() else {
        return Ok(());
    };
    for part in pkg.names() {
        let typ = ct.lookup(&part);
        if !matches!(
            typ.as_deref(),
            Some(ooxml_ctypes::CT_DRAWINGML_CHART | ooxml_ctypes::CTMS_OFFICE_CHARTEX)
        ) {
            continue;
        }
        let Ok(text) = ws.part_text(&part) else {
            continue;
        };
        if !may_name(&text, &e.sheet) {
            continue;
        }
        if let Ok(Some(moved)) = chart_range(&text, ws.order(), e) {
            return Err(Refused {
                construct: format!("the chart range {moved} ({part})"),
                ..Refused::default()
            }
            .into());
        }
    }
    Ok(())
}

/// ChartRange returns the first formula of a chart or chartEx part (xml
/// its whole text) that e would change or cannot rewrite, None when there
/// is none: the text of its f, nf and sqref elements (c:f, cx:f, cx:nf, and
/// the extensions' c15:f and c15:sqref). order is the workbook's sheets in
/// tab order. A reference with no sheet names no cell in a chart and is
/// passed over.
pub fn chart_range(
    xml: &str,
    order: Vec<String>,
    e: &xlsx_formula::Edit,
) -> Result<Option<String>> {
    let mut v = ChartVisitor {
        sheets: xlsx_formula::Sheets {
            // "?" is no sheet's name, so a reference without one stays.
            own: "?".to_string(),
            order,
        },
        edit: e,
        depth: 0,
        formula: 0,
        text: String::new(),
        moved: None,
    };
    ooxml_tree::scan_borrowed(xml, &mut v)?;
    Ok(v.moved)
}

/// chartVisitor finds the first formula of a chart part that edit moves.
struct ChartVisitor<'g> {
    sheets: xlsx_formula::Sheets,
    edit: &'g xlsx_formula::Edit,
    /// The open elements.
    depth: i64,
    /// The depth of the open f, nf or sqref element (0 for none).
    formula: i64,
    text: String,
    moved: Option<String>,
}

impl<'a> ooxml_tree::ScanVisitor<'a> for ChartVisitor<'_> {
    /// Start notes the start of a formula.
    fn start(&mut self, n: ooxml_tree::ScanNode<'a>) -> Result<()> {
        self.depth += 1;
        if matches!(n.local(), "f" | "nf" | "sqref") && self.formula == 0 {
            self.formula = self.depth;
            self.text.clear();
        }
        Ok(())
    }

    /// Leaf collects a formula's text.
    fn leaf(&mut self, n: ooxml_tree::ScanNode<'a>) -> Result<()> {
        if self.formula > 0 {
            self.text.push_str(&n.data());
        }
        Ok(())
    }

    /// End shifts a complete formula and keeps the first one that changes.
    fn end(&mut self, _: ooxml_tree::ScanNode<'a>) -> Result<()> {
        if self.formula == self.depth {
            self.formula = 0;
            if self.moved.is_none()
                && !xlsx_formula::shift(&self.text, &self.sheets, self.edit)
                    .is_ok_and(|out| out == self.text)
            {
                self.moved = Some(std::mem::take(&mut self.text));
            }
        }
        self.depth -= 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_formula::EditKind::InsertRows;

    // Which formulas of a chart part an edit moves.
    #[test]
    fn chart_ranges() {
        let e = xlsx_formula::Edit {
            sheet: "Data".into(),
            kind: InsertRows,
            at: 15,
            count: 1,
        };
        let order = vec!["Data".to_string(), "Other".to_string()];
        for (name, body, want) in [
            (
                "below",
                "<c:f>Data!$A$20:$A$30</c:f>",
                Some("Data!$A$20:$A$30"),
            ),
            ("above", "<c:f>Data!$A$2:$A$14</c:f>", None),
            (
                "second",
                "<c:f>Data!$A$1</c:f><c:f>'Data'!$B$20</c:f>",
                Some("'Data'!$B$20"),
            ),
            ("other sheet", "<c:f>Other!$A$20</c:f>", None),
            ("no sheet", "<c:f>$A$20</c:f>", None),
            ("whole columns", "<c:f>Data!$A:$A</c:f>", None),
            (
                "name formula",
                "<c:nf>Data!$B$20</c:nf>",
                Some("Data!$B$20"),
            ),
            (
                "extension",
                r#"<e:sqref xmlns:e="e">Data!$A$15</e:sqref>"#,
                Some("Data!$A$15"),
            ),
        ] {
            let xml = format!(r#"<c:v xmlns:c="c">{body}</c:v>"#);
            let got = chart_range(&xml, order.clone(), &e).unwrap();
            assert_eq!(got.as_deref(), want, "{name}");
        }
        assert!(chart_range("<a><f>", order, &e).is_err());
    }
}
