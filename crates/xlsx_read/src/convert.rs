use crate::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use xlsx_model::{ArrayKind, Value, ValueKind};
use xlsx_numfmt::Kind;
use xlsx_sheet::{FormulaType, RawCell};

/// converter turns the RawCells of one sheet into Entries. It is built
/// per sheet scan and used from the Scan callback, so the Index it holds
/// is the one being built (masters and anchors seen so far).
#[derive(Clone, Default)]
pub(crate) struct Converter {
    pub(crate) src: ValueSource,
    pub(crate) sheet: String,
    pub(crate) ix: RefCell<Option<Rc<xlsx_sheet::Index>>>,
    /// notes receives the converter's notes; nil drops them (Value).
    pub(crate) notes: Option<Rc<xlsx_model::Notes>>,
    /// meta is the metadata part, loaded once (nil when absent or
    /// unreadable).
    pub(crate) meta: Option<Rc<Metadata>>,
    /// sst is loaded on the first t="s" cell (find skips the sst when a
    /// sheet has none; survey R12).
    pub(crate) sst_done: Cell<bool>,
    pub(crate) sst: RefCell<Option<Rc<xlsx_sheet::SST>>>,
    /// long are the shared string items and master formulas (by
    /// Index.Masters position) found longer than Excel allows: noted once
    /// per cell, never decoded or translated again.
    pub(crate) long_sst: RefCell<HashSet<i64>>,
    pub(crate) long_master: RefCell<HashSet<i64>>,
    /// fits and hidden bound the work on what a view does not show
    /// (entry_in).
    pub(crate) fits: RefCell<Bitset>,
    pub(crate) hidden: Cell<i64>,
}

/// newConverter makes a converter for the named sheet of b (b not nil):
/// its notes go to b.Notes, and it loads b.Styles and b.Metadata now and
/// the shared strings on first need. The caller sets ix from each
/// sheet.Row's Index before converting that row's cells.
pub(crate) fn new_converter(b: &Rc<Book>, sheet_name: &str) -> Rc<Converter> {
    let book = b.clone();
    let mut src = ValueSource {
        sst: Some(Rc::new(move || book.sst())),
        date1904: b.date1904,
        kind: None,
    };
    if let Some(st) = b.styles() {
        src.kind = Some(Rc::new(move |xf| st.kind(xf)));
    }
    Rc::new(Converter {
        src,
        sheet: sheet_name.to_string(),
        notes: Some(b.notes.clone()),
        meta: b.metadata(),
        ..Converter::default()
    })
}

/// ValueSource is what decoding a stored cell value needs of its
/// workbook: the shared strings (SST, called on the first t="s" cell; a
/// nil SST or answer means missing or unreadable), the date system, and
/// the number format of a cellXfs entry, as Styles.Kind answers (nil
/// Kind: the workbook has no readable styles part).
#[derive(Clone, Default)]
pub struct ValueSource {
    pub sst: Option<Rc<dyn Fn() -> Option<Rc<xlsx_sheet::SST>>>>,
    pub date1904: bool,
    pub kind: Option<Rc<dyn Fn(i64) -> Option<(Kind, Rc<str>)>>>,
}

/// Value returns the value read shows for the stored cell rc (ok false:
/// it shows none), by the rules of converter.value with src's parts; the
/// notes read would add are dropped. It is how a write decides that a
/// value equals what read shows, in read's own decoded domain.
pub fn value(rc: &RawCell, src: &ValueSource) -> Option<Value> {
    Converter {
        src: src.clone(),
        ..Converter::default()
    }
    .value(rc)
}

impl Converter {
    /// entry converts one cell. ok is false when the cell has nothing to show
    /// in any view: no readable value and no derivable formula and no array
    /// membership (each problem was noted).
    ///
    /// Rules:
    ///
    ///   - Value (value): see value.
    ///   - Formula: a cell with <f>:
    ///   - Normal, Array, UnknownType: "=" + formula.Display(F.Text). An
    /// ```text
    ///     empty text gives no formula (a NoteFormula note).
    /// ```
    ///   - Shared with text (a master): as Normal.
    ///   - Shared without text (a child): the master in effect at this cell,
    /// ```text
    ///     ix.Masters()[rc.Master-1] (resolved by the scan in document order;
    ///     never Index.Master(si), which an si reused later in the row would
    ///     answer wrongly), formula.Translate(text, master cell, this cell),
    ///     then Display. rc.Master 0, or Translate refusing: no formula, a
    ///     NoteFormula note with a fixed reason ("shared formula has no master
    ///     before this cell", "shared formula cannot be written out for this
    ///     cell") so the notes aggregate.
    /// ```
    ///   - DataTable: Formula "=" + Display(F.Text) when F.Text is not
    /// ```text
    ///     empty, else none; Array model.DataTable; always a NoteDataTable
    ///     note at the anchor naming ref, r1, r2, dt2D and dtr.
    /// ```
    ///   - Array: Array is Metadata.ArrayKind(rc.CM); UnknownArray adds a
    /// ```text
    ///     NoteArray note. Dynamic anchors show as plain formula cells.
    /// ```
    ///   - Members (rc.In != 0): Spill is model.Cell of the anchor; Array is
    /// ```text
    ///     the anchor's kind (as above, for its CM; DataTable for a data
    ///     table). A member's own value is shown as for any cell.
    /// ```
    ///   - rc.VM != 0: a NoteRichValue note; the stored value is shown.
    pub(crate) fn entry(&self, rc: &RawCell) -> Option<xlsx_model::Entry> {
        let value = self.value(rc).unwrap_or_default();
        self.complete(rc, value, self.formula_text(rc))
    }

    /// complete is the entry of rc with its value and formula, the array
    /// membership and the notes on what is not modelled; it is none when
    /// entry is.
    pub(crate) fn complete(
        &self,
        rc: &RawCell,
        value: Value,
        formula: String,
    ) -> Option<xlsx_model::Entry> {
        let mut e = xlsx_model::Entry {
            value,
            formula,
            ..Default::default()
        };
        if rc.f.present {
            match rc.f.type_ {
                FormulaType::Array => e.array = self.array_kind(rc, rc.cm),
                FormulaType::DataTable => {
                    e.array = ArrayKind::DataTable;
                    let (ref_, r1, r2) = (
                        data_table_ref(&rc.f.ref_, true),
                        data_table_ref(&rc.f.r1, false),
                        data_table_ref(&rc.f.r2, false),
                    );
                    self.note(
                        rc,
                        xlsx_model::NOTE_DATA_TABLE,
                        &format!(
                            "data table: ref={ref_}, r1={r1}, r2={r2}, dt2D={}, dtr={}",
                            rc.f.dt2_d, rc.f.dtr
                        ),
                    );
                }
                _ => {}
            }
        }
        if let Some(a) = self.index().and_then(|ix| ix.anchor_at(rc.in_)) {
            e.spill = xlsx_model::cell(&self.sheet, a.row, a.col);
            e.array = match a.type_ {
                FormulaType::DataTable => ArrayKind::DataTable,
                _ => self.array_kind(rc, a.cm),
            };
        }
        if rc.vm != 0 {
            self.note(
                rc,
                xlsx_model::NOTE_RICH_VALUE,
                "value metadata is not modelled; the stored value is shown",
            );
        }
        e.shown(xlsx_model::VIEW_CELLS).then_some(e)
    }

    /// index is the Index of the scan the converter is used in, if any.
    fn index(&self) -> Option<Rc<xlsx_sheet::Index>> {
        self.ix.borrow().clone()
    }

    /// value converts a cell's stored value. ok false means no value (the
    /// cell stores none, or it cannot be read and a NoteValue note says why;
    /// the reason names the problem, never the text).
    ///
    /// ```text
    ///     T          stored                    value
    ///     "s"        <v> index                 String: SST().Text(index); a bad index, a
    ///                                          missing or unreadable sst: none, NoteValue
    ///     "str"      <v> text                  String: UnescapeX(V); a formula cell's text result
    ///     "inlineStr" <is>                     String: UnescapeX(IS) (also when <v> is present)
    ///     "b"        "1"/"0" ("true"/"false")  Bool; anything else: none, NoteValue
    ///     "e"        <v> text                  Error: V as stored
    ///     "n", ""    <v> number                number (see below); not a number
    ///                                          (model.ParseNumber): none, NoteValue
    ///     "d"        ISO 8601 text             date (see below)
    ///     other      –                         none, NoteValue ("unknown cell type")
    /// ```
    ///
    /// A cell with no <v> (and no <is>) has no value: a formula without a
    /// cached result, or a style-only cell.
    ///
    /// Numbers: Styles.Kind(rc.S) classifies the cell's format.
    ///
    ///   - Date, DateTime, Time: numfmt.Serial(v, Book.Date1904, kind); ok
    /// ```text
    ///     gives Date (Key "date") or Time (Key "time"). Not ok: the number,
    ///     with a NoteSerial note ("serial below 61 in the 1900 date system",
    ///     "serial outside the dates a cell can show"; decision 9).
    /// ```
    ///   - Duration: the number, with a NoteDuration note naming the format
    /// ```text
    ///     code (cut to 64 bytes; decision 9).
    /// ```
    ///   - General, Number, Text, or no style: the number.
    ///
    /// Strict t="d" (ISO 8601 "2024-03-01", "2024-03-01T13:30:00",
    /// "2024-03-01T13:30:00.000", optionally "Z"; a time-only "13:30:00" or
    /// "T13:30:00"): the date part and the time part as parsed (a date must
    /// exist on the calendar, a time be below 24:00:00), then: a time-only
    /// text gives {"time"}; otherwise the cell's format kind picks the form:
    /// Time gives {"time"} (the time part); Date gives {"date":"YYYY-MM-DD"};
    /// DateTime, or any other kind with a non-midnight time, gives
    /// {"date":"...T..."}; otherwise {"date":"YYYY-MM-DD"}. Fractional seconds are rounded as numfmt.Serial
    /// rounds (half away from zero). Text that does not parse: the String
    /// as stored, with a NoteValue note.
    pub(crate) fn value(&self, rc: &RawCell) -> Option<Value> {
        if !rc.has_v && !rc.has_is {
            return None;
        }
        let bool_ = |b| {
            Some(Value {
                kind: ValueKind::Bool,
                bool: b,
                ..Value::default()
            })
        };
        let reason = match &*rc.t {
            "inlineStr" => {
                if rc.has_is {
                    return self.text(rc, xlsx_sml::unescape_x(&rc.is).into());
                }
                "inline string has no text element"
            }
            "s" => match self.shared_string(rc) {
                Ok(text) => {
                    return Some(Value {
                        kind: ValueKind::String,
                        text,
                        ..Value::default()
                    });
                }
                Err(reason) => reason,
            },
            "str" => {
                if rc.has_v {
                    return self.text(rc, xlsx_sml::unescape_x(&rc.v).into());
                }
                return None;
            }
            // Past here the cell without a <v> has no value.
            "b" | "e" | "n" | "" | "d" if !rc.has_v => return None,
            "b" => match &*rc.v {
                "1" | "true" => return bool_(true),
                "0" | "false" => return bool_(false),
                _ => "boolean value cannot be read",
            },
            "e" => {
                return Some(Value {
                    kind: ValueKind::Error,
                    text: rc.v.to_string(),
                    ..Value::default()
                });
            }
            "n" | "" => {
                if let Some(v) = xlsx_model::parse_number(&rc.v) {
                    return Some(self.number(rc, v));
                }
                "numeric value cannot be read"
            }
            "d" => {
                let (k, _) = self.style_kind(rc);
                let text = xlsx_sml::unescape_x(&rc.v);
                if let Some(v) = iso_date(&text, k) {
                    return Some(v);
                }
                let v = self.text(rc, text.into())?;
                self.note(
                    rc,
                    xlsx_model::NOTE_VALUE,
                    "ISO date cannot be read; the stored text is shown",
                );
                return Some(v);
            }
            _ => "unknown cell type",
        };
        self.note(rc, xlsx_model::NOTE_VALUE, reason);
        None
    }

    /// shared_string is the text of a t="s" cell, or why it has none.
    fn shared_string(&self, rc: &RawCell) -> Result<String, &'static str> {
        let idx = xlsx_sml::parse_index(&rc.v)
            .filter(|_| rc.has_v)
            .ok_or("shared string index cannot be read")?;
        if !self.sst_done.replace(true)
            && let Some(sst) = &self.src.sst
        {
            let sst = sst();
            self.sst.replace(sst);
        }
        let sst = self
            .sst
            .borrow()
            .clone()
            .ok_or("shared strings are missing or unreadable")?;
        if self.long_sst.borrow().contains(&idx) {
            return Err(TOO_LONG_TEXT);
        }
        let text = sst
            .text(idx)
            .map_err(|_| "shared string index is not in the shared strings")?;
        if xlsx_model::text_len(&text, xlsx_model::MAX_TEXT) > xlsx_model::MAX_TEXT {
            self.long_sst.borrow_mut().insert(idx);
            return Err(TOO_LONG_TEXT);
        }
        Ok(text)
    }

    /// number is the value of a numeric cell with style xf (the Numbers
    /// rules of value).
    pub(crate) fn number(&self, rc: &RawCell, v: f64) -> Value {
        let (k, code) = self.style_kind(rc);
        match k {
            Kind::Date | Kind::DateTime | Kind::Time => {
                if let Some(date) = xlsx_numfmt::serial(v, self.src.date1904, k) {
                    let kind = if date.key == "time" {
                        ValueKind::Time
                    } else {
                        ValueKind::Date
                    };
                    match &*xlsx_numfmt::hidden(v, k) {
                        "time" => {
                            self.note(rc, xlsx_model::NOTE_VALUE, "stored value also has a time of day; the format shows the date only");
                        }
                        "days" => {
                            self.note(
                                rc,
                                xlsx_model::NOTE_VALUE,
                                "stored value also has whole days; the format shows the time only",
                            );
                        }
                        _ => {}
                    }
                    return Value {
                        kind,
                        text: date.text,
                        ..Value::default()
                    };
                }
                let below = !self.src.date1904 && k != Kind::Time && v < 61.0;
                let reason = if below {
                    "serial below 61 in the 1900 date system"
                } else {
                    "serial outside the dates a cell can show"
                };
                self.note(rc, xlsx_model::NOTE_SERIAL, reason);
            }
            Kind::Duration => {
                let code = code.as_bytes();
                let code = gostd::fmt::s_bytes(&code[..code.len().min(64)]);
                self.note(
                    rc,
                    xlsx_model::NOTE_DURATION,
                    &format!("duration is shown as a number; format {code}"),
                );
            }
            _ => {}
        }
        Value {
            kind: ValueKind::Number,
            num: v,
            ..Value::default()
        }
    }
}

/// isoDate converts a Strict t="d" text for a cell of kind k (the
/// t="d" rules of value).
pub(crate) fn iso_date(text: &str, k: Kind) -> Option<Value> {
    let text = text.strip_suffix('Z').unwrap_or(text);
    let b = text.as_bytes();
    let time_only = b.len() >= 3 && (b[0] == b'T' || b[2] == b':');
    let dated;
    let text = if time_only {
        dated = format!("2000-01-01T{}", text.strip_prefix('T').unwrap_or(text));
        &dated
    } else {
        text
    };
    let (layout, base_len) = if text.len() > 10 {
        ("2006-01-02T15:04:05", 19)
    } else {
        ("2006-01-02", 10)
    };
    if text.len() < base_len {
        return None;
    }
    if let [first, digits @ ..] = &text.as_bytes()[base_len..]
        && (*first != b'.'
            || digits.is_empty()
            || base_len != 19
            || !digits.iter().all(u8::is_ascii_digit))
    {
        return None;
    }
    let t = gostd::time::parse(layout, text).ok()?;
    let non_midnight = t.clock() != (0, 0, 0) || t.nanosecond() != 0;
    let t = t.round(gostd::time::SECOND);
    if time_only || k == Kind::Time {
        return Some(Value {
            kind: ValueKind::Time,
            text: t.format("15:04:05"),
            ..Value::default()
        });
    }
    if t.year() > 9999 {
        return None;
    }
    let mut out = t.format("2006-01-02");
    if k != Kind::Date && (k == Kind::DateTime || non_midnight) {
        out.push('T');
        out += &t.format("15:04:05");
    }
    Some(Value {
        kind: ValueKind::Date,
        text: out,
        ..Value::default()
    })
}

impl Converter {
    /// formulaText is the display formula of a cell with <f> ("" when it
    /// cannot be derived; the Formula rules of entry).
    pub(crate) fn formula_text(&self, rc: &RawCell) -> String {
        if !rc.f.present {
            return String::new();
        }
        let none = |reason: &str| {
            self.note(rc, xlsx_model::NOTE_FORMULA, reason);
            String::new()
        };
        let translated;
        let mut text: &str = &rc.f.text;
        if text.is_empty() && rc.f.type_ == FormulaType::Shared {
            // A master found too long is not looked up again.
            if self.long_master.borrow().contains(&rc.master) {
                return none(TOO_LONG_FORMULA);
            }
            let Some(m) = self.index().and_then(|ix| ix.master_at(rc.master)) else {
                return none("shared formula has no master before this cell");
            };
            let from = xlsx_formula::FormulaCell {
                row: m.row,
                col: m.col,
                ..Default::default()
            };
            let to = xlsx_formula::FormulaCell {
                row: rc.row,
                col: rc.col,
                ..Default::default()
            };
            match xlsx_formula::translate(&m.text, from, to) {
                Ok(t) => translated = t,
                Err(_) => return none("shared formula cannot be written out for this cell"),
            }
            text = &translated;
        }
        if text.is_empty() {
            if rc.f.type_ != FormulaType::DataTable {
                return none("formula has no text");
            }
            return String::new();
        }
        let shown = format!("={}", xlsx_formula::display(text));
        if xlsx_model::text_len(&shown, xlsx_model::MAX_FORMULA + 1) > xlsx_model::MAX_FORMULA + 1 {
            // (+1: the "=" is not counted.)
            if rc.master > 0 {
                self.long_master.borrow_mut().insert(rc.master);
            }
            return none(TOO_LONG_FORMULA);
        }
        shown
    }
}

/// The fixed reasons of over-long content (model.MaxText, MaxFormula).
pub(crate) const TOO_LONG_TEXT: &str = "text is longer than Excel's 32,767 characters; left out";

pub(crate) const TOO_LONG_FORMULA: &str =
    "formula is longer than Excel's 8,192 characters; left out";

impl Converter {
    /// text is a string value, or none with a note when it is longer than
    /// Excel allows.
    pub(crate) fn text(&self, rc: &RawCell, s: String) -> Option<Value> {
        if xlsx_model::text_len(&s, xlsx_model::MAX_TEXT) > xlsx_model::MAX_TEXT {
            self.note(rc, xlsx_model::NOTE_VALUE, TOO_LONG_TEXT);
            return None;
        }
        Some(Value {
            kind: ValueKind::String,
            text: s,
            ..Value::default()
        })
    }

    /// note records a fixed per-cell reason, aggregated within the sheet.
    pub(crate) fn note(&self, rc: &RawCell, kind: &str, reason: &str) {
        if let Some(notes) = &self.notes {
            notes.add_cell(kind, &self.sheet, rc.row, rc.col, reason);
        }
    }

    /// shows_number reports whether a numeric cell is shown as a number, with
    /// nothing noted of its style.
    pub(crate) fn shows_number(&self, rc: &RawCell) -> bool {
        let Some(kind) = &self.src.kind else {
            return rc.sok;
        };
        rc.sok
            && kind(rc.s)
                .is_some_and(|(k, _)| matches!(k, Kind::General | Kind::Number | Kind::Text))
    }

    /// styleKind resolves the number format, noting an invalid style index.
    pub(crate) fn style_kind(&self, rc: &RawCell) -> (Kind, Rc<str>) {
        if !rc.sok {
            self.note(
                rc,
                xlsx_model::NOTE_VALUE,
                "style index cannot be read; the value is shown without a number format",
            );
            return Default::default();
        }
        let Some(kind) = &self.src.kind else {
            return Default::default();
        };
        kind(rc.s).unwrap_or_else(|| {
            self.note(
                rc,
                xlsx_model::NOTE_VALUE,
                &format!("style index {} is not in cellXfs", rc.s),
            );
            Default::default()
        })
    }

    /// arrayKind resolves an array's metadata, noting an unresolved chain.
    pub(crate) fn array_kind(&self, rc: &RawCell, cm: i64) -> ArrayKind {
        let k = match &self.meta {
            Some(meta) => meta.array_kind(cm),
            None => Metadata::default().array_kind(cm),
        };
        if k == ArrayKind::UnknownArray {
            self.note(
                rc,
                xlsx_model::NOTE_ARRAY,
                "array kind cannot be derived from the cell metadata",
            );
        }
        k
    }
}

/// dataTableRef keeps notes bounded to parsed addresses, never arbitrary text.
pub(crate) fn data_table_ref(text: &str, area: bool) -> String {
    if text.is_empty() {
        return "absent".to_string();
    }
    let shown = if area {
        xlsx_formula::parse_area(text).map(|r| r.string())
    } else {
        xlsx_formula::parse_cell(text).map(|c| c.string())
    };
    shown.unwrap_or_else(|| "unreadable".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// json is v as read shows it, "" for none.
    fn json(v: Option<Value>) -> String {
        let mut b = String::new();
        if let Some(v) = v {
            v.append_json(&mut b);
        }
        b
    }

    /// converter has notes and shows every cell in number format kind and
    /// code.
    fn converter(kind: Kind, code: &'static str) -> Converter {
        let src = ValueSource {
            kind: Some(Rc::new(move |xf| (xf < 100).then(|| (kind, code.into())))),
            ..ValueSource::default()
        };
        Converter {
            src,
            sheet: "S".into(),
            notes: Some(Rc::default()),
            ..Converter::default()
        }
    }

    /// cell is the cell B2 of type t storing v.
    fn cell(t: &str, v: &str) -> RawCell {
        RawCell {
            row: 2,
            col: 2,
            t: t.into(),
            sok: true,
            v: v.into(),
            has_v: true,
            ..RawCell::default()
        }
    }

    fn reasons(c: &Converter) -> Vec<String> {
        c.notes
            .iter()
            .flat_map(|n| n.list())
            .map(|n| n.reason)
            .collect()
    }

    #[test]
    fn iso_dates() {
        for (text, kind, want) in [
            (
                "2024-03-01T00:00:00",
                Kind::General,
                r#"{"date":"2024-03-01"}"#,
            ),
            ("2024-03-01", Kind::General, r#"{"date":"2024-03-01"}"#),
            (
                "2024-03-01T13:30:00",
                Kind::General,
                r#"{"date":"2024-03-01T13:30:00"}"#,
            ),
            (
                "2024-03-01T13:30:00Z",
                Kind::Date,
                r#"{"date":"2024-03-01"}"#,
            ),
            (
                "2024-03-01T13:30:00.600",
                Kind::DateTime,
                r#"{"date":"2024-03-01T13:30:01"}"#,
            ),
            (
                "2024-03-01T23:59:59.6",
                Kind::DateTime,
                r#"{"date":"2024-03-02T00:00:00"}"#,
            ),
            (
                "2024-03-01",
                Kind::DateTime,
                r#"{"date":"2024-03-01T00:00:00"}"#,
            ),
            ("1899-12-31T13:30:00", Kind::Time, r#"{"time":"13:30:00"}"#),
            ("13:30:00", Kind::Time, r#"{"time":"13:30:00"}"#),
            ("T13:30:00", Kind::General, r#"{"time":"13:30:00"}"#),
            ("garbage", Kind::General, ""),
            ("2024-02-30", Kind::General, ""),
            ("2024-03-01T25:00:00", Kind::General, ""),
            ("9999-12-31T23:59:59.9", Kind::General, ""),
            ("2024-03-01T13:30:00.", Kind::General, ""),
            ("2024-03-01T13:30:0é", Kind::General, ""),
            ("é:", Kind::General, ""),
            ("2024-03-01T13:30:00é", Kind::General, ""),
            ("", Kind::General, ""),
        ] {
            assert_eq!(
                json(iso_date(text, kind)),
                want,
                "iso_date({text:?}, {kind:?})"
            );
        }
    }

    #[test]
    fn hidden_serial_parts() {
        for (kind, v, want, reason) in [
            (
                Kind::Date,
                "45352.5",
                r#"{"date":"2024-03-01"}"#,
                "stored value also has a time of day; the format shows the date only",
            ),
            (
                Kind::Time,
                "1.25",
                r#"{"time":"06:00:00"}"#,
                "stored value also has whole days; the format shows the time only",
            ),
            (Kind::Date, "45352", r#"{"date":"2024-03-01"}"#, ""),
            (
                Kind::Date,
                "60",
                "60",
                "serial below 61 in the 1900 date system",
            ),
            (
                Kind::Date,
                "1e9",
                "1000000000",
                "serial outside the dates a cell can show",
            ),
            (
                Kind::Duration,
                "1.5",
                "1.5",
                "duration is shown as a number; format [h]:mm",
            ),
        ] {
            let c = converter(kind, "[h]:mm");
            assert_eq!(json(c.value(&cell("", v))), want, "{kind:?} {v}");
            assert_eq!(reasons(&c).join("|"), reason, "{kind:?} {v}");
        }
    }

    #[test]
    fn values() {
        for (t, v, want, reason) in [
            ("b", "true", "true", ""),
            ("b", "2", "", "boolean value cannot be read"),
            ("e", "#N/A", r##"{"error":"#N/A"}"##, ""),
            ("n", "x", "", "numeric value cannot be read"),
            ("str", "a_x0041_", r#""aA""#, ""),
            ("s", "x", "", "shared string index cannot be read"),
            ("s", "0", "", "shared strings are missing or unreadable"),
            ("inlineStr", "x", "", "inline string has no text element"),
            ("q", "x", "", "unknown cell type"),
            (
                "d",
                "soon",
                r#""soon""#,
                "ISO date cannot be read; the stored text is shown",
            ),
        ] {
            let c = converter(Kind::General, "");
            assert_eq!(json(c.value(&cell(t, v))), want, "{t} {v}");
            assert_eq!(reasons(&c).join("|"), reason, "{t} {v}");
        }
        // A cell without a <v>.
        let c = converter(Kind::General, "");
        assert_eq!(
            json(c.value(&RawCell {
                has_v: false,
                ..cell("n", "")
            })),
            ""
        );
        assert!(reasons(&c).is_empty());
        // A style index that is not in cellXfs, and one that does not parse.
        assert_eq!(
            json(c.value(&RawCell {
                s: 100,
                ..cell("n", "1")
            })),
            "1"
        );
        assert_eq!(
            json(c.value(&RawCell {
                sok: false,
                ..cell("n", "1")
            })),
            "1"
        );
        assert_eq!(
            reasons(&c),
            [
                "style index 100 is not in cellXfs",
                "style index cannot be read; the value is shown without a number format"
            ]
        );
    }

    #[test]
    fn long_content_is_left_out() {
        let c = converter(Kind::General, "");
        assert!(c.value(&cell("str", &"x".repeat(32768))).is_none());
        assert_eq!(reasons(&c), [TOO_LONG_TEXT]);
        assert!(c.value(&cell("str", &"x".repeat(32767))).is_some());
    }

    #[test]
    fn data_table_refs() {
        for (text, area, want) in [
            ("", true, "absent"),
            ("B2:C3", true, "B2:C3"),
            ("B2", false, "B2"),
            ("<x>", true, "unreadable"),
        ] {
            assert_eq!(data_table_ref(text, area), want);
        }
    }
}
