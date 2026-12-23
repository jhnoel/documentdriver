use crate::*;
use xlsx_model::{Entry, VIEW_FORMULAS, VIEW_VALUES, Value, ValueKind, View};
use xlsx_sheet::{FormulaType, RawCell};

/// Bounds of the formulas a values read writes out only to note what is
/// wrong with them: a master of at most SHORT_MASTER bytes always is, longer
/// ones up to MAX_HIDDEN bytes in all.
const SHORT_MASTER: i64 = 256;

const MAX_HIDDEN: i64 = 4 << 20;

impl Converter {
    /// entry_in is entry for a read that shows view. The entry of a cell the
    /// view shows is entry's, and so are its notes; a cell it does not show
    /// costs little: a formulas read looks at the text of a shared string
    /// once, and a values read stops writing out long shared formulas past
    /// MAX_HIDDEN (their notes stop there too).
    pub(crate) fn entry_in(&self, rc: &RawCell, view: View) -> Option<Entry> {
        match view {
            VIEW_FORMULAS => self.formula_entry(rc),
            VIEW_VALUES => self.value_entry(rc),
            _ => self.entry(rc),
        }
    }

    /// formula_entry is entry_in of the formulas view: a shared string known
    /// to have a value, so one that notes nothing, is read again only for a
    /// cell that is shown.
    fn formula_entry(&self, rc: &RawCell) -> Option<Entry> {
        let shared = rc.t == "s" && rc.has_v;
        let Some(idx) = xlsx_sml::parse_index(&rc.v).filter(|_| shared) else {
            return self.entry(rc);
        };
        if !self.fits.borrow().has(idx) {
            let e = self.entry(rc)?;
            if e.value.kind == ValueKind::String
                && let Some(sst) = &*self.sst.borrow()
            {
                let mut fits = self.fits.borrow_mut();
                if fits.0.is_empty() {
                    *fits = new_bitset(sst.len());
                }
                fits.set(idx);
            }
            return Some(e);
        }
        let mut e = self.complete(rc, Value::default(), self.formula_text(rc))?;
        if e.shown(VIEW_FORMULAS) {
            e.value = self.value(rc).unwrap_or_default();
        }
        Some(e)
    }

    /// value_entry is entry_in of the values view: the child of a long shared
    /// formula in a cell without a readable value is written out only within
    /// MAX_HIDDEN.
    fn value_entry(&self, rc: &RawCell) -> Option<Entry> {
        let value = self.value(rc);
        let child = rc.f.present && rc.f.type_ == FormulaType::Shared && rc.f.text.is_empty();
        if value.is_none()
            && child
            && !self.long_master.borrow().contains(&rc.master)
            && let Some(n) = self.master_len(rc).filter(|&n| n > SHORT_MASTER)
        {
            if self.hidden.get() >= MAX_HIDDEN {
                return self.complete(rc, Value::default(), String::new());
            }
            self.hidden.set(self.hidden.get() + n);
        }
        self.complete(rc, value.unwrap_or_default(), self.formula_text(rc))
    }

    /// master_len is the length of the text of rc's master, if it has one.
    fn master_len(&self, rc: &RawCell) -> Option<i64> {
        let ix = self.ix.borrow();
        let master = ix.as_ref()?.master_at(rc.master)?;
        Some(master.text.len() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures_test::*;
    use std::rc::Rc;
    use xlsx_sheet::ScanOptions;

    /// scan calls cell for each cell of the first sheet of f, with a
    /// converter that has its row's index, and returns the notes.
    fn scan(
        f: &Fx,
        cell: impl Fn(&Converter, &RawCell) + 'static,
    ) -> (Rc<Converter>, Vec<xlsx_model::Note>) {
        let b = open_book(&f.zip().into(), &Options::default()).unwrap();
        let text = b.sheet_text(&b.sheets[0]).unwrap();
        let conv = new_converter(&b, &b.sheets[0].name);
        let c = conv.clone();
        let opt = ScanOptions {
            from: 1,
            to: xlsx_formula::MAX_ROWS,
            row: Some(Rc::new(move |r: &xlsx_sheet::Row| {
                c.ix.replace(r.index.clone());
                r.cells.iter().for_each(|rc| cell(&c, rc));
                Ok(())
            })),
            ..ScanOptions::default()
        };
        xlsx_sheet::scan(text.text().unwrap(), &opt).unwrap();
        (conv, b.notes.list())
    }

    /// one_sheet is a book of one sheet of rows and one shared string.
    fn one_sheet(rows: String, sst: &str) -> Fx {
        Fx {
            sst: vec![sst.to_string().leak()],
            sheets: vec![FxSheet {
                name: "S",
                rows,
                ..FxSheet::default()
            }],
            ..Fx::default()
        }
    }

    /// The values and formulas views show and note what entry gives.
    #[test]
    fn entries_and_notes() {
        let formulas = one_sheet(FORMULA_ROWS.into(), "");
        let mixed = concat!(
            r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>0</v></c><c r="C1" t="s"><f>A1</f><v>0</v></c>"#,
            r#"<c r="D1" t="s"><f t="shared" si="7"/><v>0</v></c><c r="E1" t="s"><v>9</v></c><c r="F1" t="s" vm="1"><v>0</v></c></row>"#
        );
        let long = format!("<t>{}</t>", "x".repeat(xlsx_model::MAX_TEXT as usize + 1));
        for f in [
            values_book(),
            formulas,
            one_sheet(mixed.into(), "<t>abc</t>"),
            one_sheet(mixed.into(), &long),
        ] {
            for view in [VIEW_VALUES, VIEW_FORMULAS] {
                let [want, got] = [false, true].map(|in_| {
                    let shown = Rc::new(std::cell::RefCell::new(Vec::new()));
                    let out = shown.clone();
                    let (_, notes) = scan(&f, move |c, rc| {
                        let e = if in_ {
                            c.entry_in(rc, view)
                        } else {
                            c.entry(rc)
                        };
                        let e = e.filter(|e| e.shown(view));
                        out.borrow_mut().extend(e.map(|e| (rc.row, rc.col, e)));
                    });
                    (shown.take(), notes)
                });
                assert_eq!(got, want, "{} {view:?}", f.sheets[0].name);
            }
        }
    }

    /// A formulas read looks at a shared string once when no cell shows it.
    #[test]
    fn hidden_values() {
        let rows = r#"<row r="1"><c r="A1" t="s"><v>0</v></c></row>"#;
        scan(&one_sheet(rows.into(), "<t>abc</t>"), |c, rc| {
            let [first, second] = [0, 1].map(|_| c.entry_in(rc, VIEW_FORMULAS));
            assert_eq!(first.unwrap().value.text, "abc");
            assert!(second.is_none_or(|e| e.value == Value::default()));
            let mut rc = rc.clone();
            rc.f.present = true;
            rc.f.text = "A2".into();
            let e = c.entry_in(&rc, VIEW_FORMULAS).unwrap();
            assert_eq!((&*e.value.text, &*e.formula), ("abc", "=A2"));
        });
    }

    /// A values read writes out at most MAX_HIDDEN bytes of long shared
    /// formulas that have no value.
    #[test]
    fn hidden_formulas() {
        let master = "A1+".repeat(1000) + "1";
        let n = master.len() as i64;
        let rows = format!(
            r#"<row r="1"><c r="B1"><f t="shared" si="0">{master}</f></c></row><row r="2"><c r="B2"><f t="shared" si="0"/></c></row>"#
        );
        let (c, _) = scan(&one_sheet(rows, ""), move |c, rc| {
            if rc.row == 2 {
                c.hidden.set(MAX_HIDDEN - 3 * n);
            }
            for _ in 0..10 * (rc.row - 1) {
                assert!(
                    c.entry_in(rc, VIEW_VALUES)
                        .is_none_or(|e| !e.shown(VIEW_VALUES))
                );
            }
        });
        let hidden = c.hidden.get();
        assert!((MAX_HIDDEN..MAX_HIDDEN + n).contains(&hidden), "{hidden}");
    }
}
