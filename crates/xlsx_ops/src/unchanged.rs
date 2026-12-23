use crate::*;
use std::rc::Rc;
use xlsx_sheet::FormulaType;

impl Env {
    /// unchanged reports whether writing v into cell c of s leaves what read
    /// shows for the cell as it is, so that the write is a no-op that touches
    /// no bytes (contract §3, §7a: a value read shows writes back as itself).
    /// Equality is decided in read's decoded domain, never by re-serialising:
    ///
    ///   - A cell with a formula: v is a formula whose text is the formula read
    ///     shows (formula.Display of the stored text; a shared child's text is
    ///     its master's, translated). An <f> with no text (not a shared
    ///     child) shows no formula, and the cell is compared by its value.
    ///   - Any other cell: v is the value read.Value decodes from it (the
    ///     shared string, the number as a double, a date or time through the
    ///     cell's number format, the error literal, the boolean), of the same
    ///     kind: Date for a date without a time, DateTime with one, Time.
    ///   - Empty (range.set's null): the cell stores no value and no formula.
    ///
    /// It never refuses: a cell that cannot be decoded is not unchanged, and
    /// the write goes the usual way.
    pub(crate) fn unchanged(
        &self,
        s: &xlsx_edit::Sheet,
        c: &xlsx_edit::EditCell,
        v: &CellValue,
    ) -> bool {
        let rc = &c.raw;
        if !c.exists {
            return v.kind == ValueKind::Empty;
        }
        // An <f> without text that is not a shared child shows no formula in
        // read (a note says why), only its value: that value is what writes
        // back as itself.
        if rc.f.present && (!rc.f.text.is_empty() || rc.f.type_ == FormulaType::Shared) {
            return v.kind == ValueKind::Formula
                && current_formula(s, c).is_some_and(|text| {
                    !text.is_empty() && xlsx_formula::display(&text) == v.text
                });
        }
        if v.kind == ValueKind::Empty {
            return !rc.has_v && !rc.has_is;
        }
        let Some(got) = xlsx_read::value(rc, &self.value_source()) else {
            return false;
        };
        use xlsx_model::ValueKind as Shown;
        let text = |kind| got.kind == kind && got.text == v.text;
        match v.kind {
            ValueKind::Number => got.kind == Shown::Number && got.num == v.num,
            ValueKind::String => text(Shown::String),
            ValueKind::Bool => got.kind == Shown::Bool && got.bool == v.bool,
            ValueKind::Error => text(Shown::Error),
            ValueKind::Date | ValueKind::DateTime => text(Shown::Date),
            ValueKind::Time => text(Shown::Time),
            ValueKind::Empty | ValueKind::Formula => false,
        }
    }

    /// valueSource is what read.Value needs of the working copy: its shared
    /// strings (none when they cannot be opened, as read shows them), its
    /// date system, and the number format of a cellXfs entry from the styles
    /// as the plan has left them (none when the part cannot be read).
    pub(crate) fn value_source(&self) -> xlsx_read::ValueSource {
        let ws = self.ws.clone();
        let styles = self.ws.styles().ok();
        xlsx_read::ValueSource {
            sst: Some(Rc::new(move || ws.sst().ok().flatten())),
            date1904: self.ws.date1904(),
            kind: styles.map(|st| {
                Rc::new(move |xf| {
                    st.num_fmt(xf)
                        .map(|(_, code)| (xlsx_numfmt::classify(&code), code.into()))
                }) as Rc<dyn Fn(i64) -> _>
            }),
        }
    }
}

/// currentFormula returns the stored formula text of cell c of s: its own
/// <f> text, or for a shared child the text of the master in effect at it
/// (the latest master of its si before it in document order, as the
/// sheet's index lists them and as the overlay still has it) translated to
/// the child. ok is false when the master cannot be found.
pub(crate) fn current_formula(s: &xlsx_edit::Sheet, c: &xlsx_edit::EditCell) -> Option<String> {
    let f = &c.raw.f;
    if !f.text.is_empty() || f.type_ != FormulaType::Shared {
        return Some(f.text.clone());
    }
    if !f.siok {
        return None;
    }
    let index = s.index()?;
    // Masters are in document order (an edit sheet's rows and cells are
    // ordered): the candidates precede the child.
    let (row, col) = index.with_masters(|masters| {
        let i = masters.partition_point(|m| (m.row, m.col) < (c.row, c.col));
        masters[..i]
            .iter()
            .rev()
            .find(|m| m.si == f.si)
            .map(|m| (m.row, m.col))
    })?;
    let cur = s.cell(row, col).ok()?;
    let mf = &cur.raw.f;
    if !cur.exists
        || !mf.present
        || mf.type_ != FormulaType::Shared
        || !mf.siok
        || mf.si != f.si
        || mf.text.is_empty()
    {
        return None;
    }
    let at = |row, col| xlsx_formula::FormulaCell {
        row,
        col,
        ..Default::default()
    };
    xlsx_formula::translate(&mf.text, at(row, col), at(c.row, c.col)).ok()
}
