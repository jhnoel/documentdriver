use crate::*;
use gostd::strings::equal_fold;

/// dropHeld returns f without the fields that cellXfs entry xf already
/// has, as read --detail styles shows them (cellfmt.Of): a colour that
/// matches (case aside), a number format, alignment or border that is
/// the same, and a default (false, general, bottom, General, none) where
/// read shows none and has no reason to leave a field out. held is true
/// when nothing is left: the cell keeps its style index. Writing what
/// read shows is then a no-op, however the part spells the elements.
pub(crate) fn drop_held(t: &xlsx_cellfmt::Lists, xf: i64, f: &CellFormat) -> (CellFormat, bool) {
    let mut f = f.clone();
    let (have, why) = xlsx_cellfmt::of(t, xf);
    let clean = why.is_empty();
    let same_str = |set: &Option<String>, shown: &Option<String>, def: &str| match (set, shown) {
        (None, _) => true,
        (Some(set), Some(shown)) => equal_fold(set, shown),
        (Some(set), None) => clean && !def.is_empty() && set == def,
    };
    let drop = |p: &mut Option<String>, shown: &Option<String>, def: &str| {
        if same_str(p, shown, def) {
            *p = None;
        }
    };
    let drop_b = |p: &mut Option<bool>, shown: Option<bool>| {
        let same = match (*p, shown) {
            (None, _) => true,
            (Some(set), Some(shown)) => set == shown,
            (Some(set), None) => clean && !set,
        };
        if same {
            *p = None;
        }
    };
    drop(&mut f.number_format, &have.number_format, "General");
    drop_b(&mut f.bold, have.bold);
    drop_b(&mut f.italic, have.italic);
    drop_b(&mut f.underline, have.underline);
    drop_b(&mut f.wrap, have.wrap);
    drop(&mut f.color, &have.color, "");
    drop(&mut f.fill, &have.fill, "");
    drop(&mut f.align, &have.align, "general");
    drop(&mut f.valign, &have.valign, "bottom");
    if let Some(border) = &f.border {
        let same_color = match (&f.border_color, &have.border_color) {
            (None, None) => true,
            (Some(a), Some(b)) => equal_fold(a, b),
            _ => false,
        };
        if same_str(&f.border, &have.border, "none") && (border == "none" || same_color) {
            f.border = None;
            f.border_color = None;
        }
    }
    let held = f == CellFormat::default();
    (f, held)
}

impl Styles {
    /// Holds reports whether cellXfs entry xf already has every field of f,
    /// as read --detail styles shows it, so that WithFormat gives xf back
    /// with nothing added; it changes nothing. An entry that exists holds
    /// even when it could not be the base of a new entry (checkBase): a
    /// format equal to what read shows needs no new entry, so a defect
    /// elsewhere in the styles part does not block it (contract §10). An
    /// entry that does not exist, or a value WithFormat refuses, does not
    /// hold: the caller writes as it would have and WithFormat reports the
    /// fault there.
    pub fn holds(&self, xf: i64, f: &CellFormat) -> bool {
        let table = self.table.borrow();
        if xf < 0 || xf >= table.xfs.len() as i64 {
            return false;
        }
        plan_format(&table, xf, f).is_ok_and(|p| {
            p.xf == xf
                && p.new_num_fmt.is_empty()
                && p.new_font.is_empty()
                && p.new_fill.is_empty()
                && p.new_border.is_empty()
                && p.new_xf.is_empty()
        })
    }

    /// Shown returns cellXfs entry xf's format as read --detail styles shows
    /// it (cellfmt.Of) and the reasons for each field it leaves out.
    pub fn shown(&self, xf: i64) -> (xlsx_cellfmt::Format, Vec<String>) {
        xlsx_cellfmt::of(&self.table.borrow(), xf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    /// Against an entry of default formats, a default is held and
    /// anything else is not.
    #[test]
    fn drop_held_defaults() {
        let t = xlsx_cellfmt::Lists {
            fonts: vec![
                "<font/>".to_string(),
                r#"<font><color rgb="FFAA00BB"/></font>"#.to_string(),
            ],
            fills: vec!["<fill><patternFill patternType=\"none\"/></fill>".to_string()],
            borders: vec!["<border/>".to_string()],
            xfs: vec![r#"<xf numFmtId="0" fontId="1" fillId="0" borderId="0"/>"#.to_string()],
            ..Default::default()
        };
        let f = CellFormat {
            number_format: some("General"),
            bold: Some(false),
            color: some("aa00bb"),
            align: some("general"),
            border: some("none"),
            ..Default::default()
        };
        assert_eq!(drop_held(&t, 0, &f), (CellFormat::default(), true));
        let f = CellFormat {
            bold: Some(true),
            wrap: Some(false),
            ..Default::default()
        };
        assert_eq!(
            drop_held(&t, 0, &f),
            (
                CellFormat {
                    bold: Some(true),
                    ..Default::default()
                },
                false
            )
        );
    }
}
