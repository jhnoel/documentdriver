use crate::*;
use xlsx_sheet::SheetBox;

impl Book {
    /// condFormats returns the entries of the sheet's conditional formats
    /// (the conditionalFormatting elements at the Index's spans of text)
    /// that have a cell in rows r1..r2, columns c1..c2, each at its whole
    /// sqref, in document order, its rules as sheet.ShowRule shows them and
    /// each dxf as cellfmt.OfDxf does. Left out, each with a
    /// NoteConditionalFormat note: a block whose sqref does not parse, that
    /// belongs to a pivot table, that holds markup the tool does not model,
    /// or one of whose rules cannot be shown (a type that is not a schema
    /// value); every block the element cannot be read for; and every
    /// extension-list (x14) conditional format that meets the rectangle,
    /// which is read-only. Noted but shown: a read-only rule, and a dxf that
    /// shows in part or names no dxfs entry. The second result holds each
    /// entry's areas, for the read's cut.
    pub(crate) fn cond_formats(
        &self,
        sh: &SheetInfo,
        text: &str,
        ix: &xlsx_sheet::Index,
        r1: i64,
        c1: i64,
        r2: i64,
        c2: i64,
    ) -> (Vec<CondFormatEntry>, Vec<Vec<SheetBox>>) {
        let mut out = Vec::new();
        let mut areas = Vec::new();
        let rect = SheetBox { r1, c1, r2, c2 };
        let id = xlsx_model::sheet_id(&sh.name);
        let note = |at: &str, reason: &str| {
            self.notes
                .add(xlsx_model::NOTE_CONDITIONAL_FORMAT, at, reason)
        };
        for span in ix.conditional_format_spans() {
            let Ok(blocks) = xlsx_sheet::read_conditional_formats(span_text(text, span)) else {
                note(&id, "a conditional format cannot be read; it is left out");
                continue;
            };
            for blk in blocks {
                if !blk.areas_ok {
                    note(
                        &id,
                        "a conditional format whose range does not parse is left out",
                    );
                    continue;
                }
                if !meets(&blk.areas, rect) {
                    continue;
                }
                let at = sqref_at(&sh.name, &blk.areas);
                if blk.pivot {
                    note(
                        &at,
                        "a pivot table's conditional format is read-only and left out",
                    );
                } else if blk.opaque {
                    note(
                        &at,
                        "the conditional format holds markup the tool does not model; it is left out",
                    );
                } else if let Some(e) = self.cond_format_entry(&at, &blk) {
                    out.push(e);
                    areas.push(blk.areas);
                }
            }
        }
        for x in ix.validation_spans().1 {
            let Ok(sqrefs) = xlsx_sheet::x14_conditional_format_sqrefs(span_text(text, x)) else {
                continue; // the sheet scanned, so this does not happen
            };
            for sq in sqrefs {
                match xlsx_sheet::sqref_boxes(&sq) {
                    None => note(
                        &id,
                        "an extension-list (x14) conditional format is read-only and left out",
                    ),
                    Some(boxes) if meets(&boxes, rect) => note(
                        &sqref_at(&sh.name, &boxes),
                        "an extension-list (x14) conditional format, such as an Excel 2010 data bar, is read-only and left out",
                    ),
                    Some(_) => {}
                }
            }
        }
        (out, areas)
    }

    /// condFormatEntry converts blk, at at, to its entry: false (with a
    /// note) when a rule cannot be shown. A read-only rule and a dxf that
    /// shows in part are noted at at.
    pub(crate) fn cond_format_entry(
        &self,
        at: &str,
        blk: &xlsx_sheet::CFBlock,
    ) -> Option<CondFormatEntry> {
        let mut e = CondFormatEntry {
            at: at.into(),
            rules: Vec::with_capacity(blk.rules.len()),
        };
        let (row, col) = xlsx_sheet::top_left(&blk.areas);
        let mut notes: Vec<String> = Vec::new();
        let mut add = |reason: String| {
            if !notes.contains(&reason) {
                notes.push(reason);
            }
        };
        for r in &blk.rules {
            let Some((v, read_only)) = xlsx_sheet::show_rule(r, row, col) else {
                self.notes.add(xlsx_model::NOTE_CONDITIONAL_FORMAT, at, "a rule's type, operator or priority is not a schema value; the conditional format is left out");
                return None;
            };
            if !read_only.is_empty() {
                add(read_only);
            }
            let mut dxf = None;
            if v.has_dxf {
                match self.dxf(v.dxf_id) {
                    Some((f, why)) => {
                        why.into_iter().for_each(&mut add);
                        dxf = Some(f).filter(|f| !f.empty());
                    }
                    None if self.styles().is_some_and(|st| st.lists.dxfs_ambiguous) => {
                        add("the styles part's dxfs list holds an mc:AlternateContent whose branches differ in entries; the format of a rule naming an entry after it is not shown".into());
                    }
                    None => {
                        add("a rule's dxfId names no dxfs entry; its format is not shown".into())
                    }
                }
            }
            e.rules.push(CondRuleEntry {
                type_: v.type_,
                priority: v.priority,
                operator: v.operator,
                formulas: v.formulas,
                text: v.text,
                rank: v.rank,
                percent: v.percent,
                bottom: v.bottom,
                above_average: v.above_average,
                equal_average: v.equal_average,
                std_dev: v.std_dev,
                dxf,
                stop_if_true: v.stop_if_true,
            });
        }
        for n in notes {
            self.notes.add(xlsx_model::NOTE_CONDITIONAL_FORMAT, at, &n);
        }
        Some(e)
    }

    /// dxf returns dxfs entry id of the workbook's styles as range.format's
    /// fields show it, the reasons for what they leave out, and false when
    /// there is no such entry (or no readable styles part).
    pub(crate) fn dxf(&self, id: i64) -> Option<(xlsx_cellfmt::Format, Vec<String>)> {
        let st = self.styles()?;
        let dxf = st.lists.dxfs.get(usize::try_from(id).ok()?)?;
        let (format, reasons) = xlsx_cellfmt::of_dxf(dxf);
        Some((crate::styles::shown_format(format), reasons))
    }
}
