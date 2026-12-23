use crate::*;

impl Book {
    /// autoFilter returns the sheet's filter (the autoFilter element at the
    /// Index's span of text) when its range meets rows r1..r2, columns
    /// c1..c2, or nil. What the entry cannot show (sheet.ShowAutoFilter's
    /// reasons) is a NoteAutoFilter note each; a sheet with more than one
    /// autoFilter element, one that cannot be read, or one whose range does
    /// not parse is left out with a note.
    pub(crate) fn auto_filter(
        &self,
        sh: &SheetInfo,
        text: &str,
        ix: &xlsx_sheet::Index,
        r1: i64,
        c1: i64,
        r2: i64,
        c2: i64,
    ) -> Option<AutoFilterEntry> {
        let spans = ix.auto_filter_spans();
        let note =
            |at: &str, reason: &str| self.notes.add(xlsx_model::NOTE_AUTO_FILTER, at, reason);
        let id = xlsx_model::sheet_id(&sh.name);
        let span = match spans[..] {
            [] => return None,
            [span] => span,
            _ => {
                note(
                    &id,
                    "the sheet has more than one autoFilter element; its filter is left out",
                );
                return None;
            }
        };
        let Ok(f) = xlsx_sheet::read_auto_filter(span_text(text, span)) else {
            note(&id, "the sheet's filter cannot be read; it is left out");
            return None;
        };
        if !f.ref_ok {
            note(
                &id,
                "the sheet's filter has a range that does not parse; it is left out",
            );
            return None;
        }
        let b = f.box_;
        if !b.meets(xlsx_sheet::SheetBox { r1, c1, r2, c2 }) {
            return None;
        }
        let (cols, left) = xlsx_sheet::show_auto_filter(&f);
        let columns = cols
            .into_iter()
            .map(|c| FilterColumnEntry {
                column: xlsx_formula::column_name(c.col),
                values: c.values,
                blank: c.blank,
                custom: c
                    .custom
                    .into_iter()
                    .map(|cf| CustomFilterEntry {
                        operator: cf.operator,
                        value: cf.value,
                    })
                    .collect(),
                and: c.and,
            })
            .collect();
        let e = AutoFilterEntry {
            at: xlsx_model::area(&sh.name, b.r1, b.c1, b.r2, b.c2),
            columns,
        };
        for why in left {
            note(&e.at, &why);
        }
        Some(e)
    }
}
