use crate::*;
use std::borrow::Cow;

/// ValueKind is the form of a cell value (docs/xlsx-contract-draft.md,
/// §7a). The zero ValueKind is no value: the cell stores none.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ValueKind {
    #[default]
    None = 0,
    Number = 1,
    String = 2,
    Bool = 3,
    Error = 4,
    Date = 5,
    Time = 6,
}

/// Value is one cell value in its agent form.
///
///   - Number: Num, always finite (a reader never builds a NaN or an
///     infinity: it leaves the cell out with a note).
///   - String: Text, already unescaped (_xHHHH_ decoded) and flattened
///     (rich text runs joined, phonetic runs dropped).
///   - Bool: Bool.
///   - Error: Text, the error literal as stored ("#N/A", "#DIV/0!").
///   - Date, Time: Text, the numfmt.Value text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Value {
    pub kind: ValueKind,
    pub num: f64,
    pub text: String,
    pub bool: bool,
}

impl Value {
    /// AppendJSON appends the value's JSON form to b:
    ///
    /// ```text
    /// Number  1200, 0.5, -3e-7 (FormatNumber)
    /// String  "Item"; {"text":"=literal"} when Text starts with "="
    /// Bool    true, false
    /// Error   {"error":"#N/A"}
    /// Date    {"date":"2024-03-01"}, {"date":"2024-03-01T13:30:00"}
    /// Time    {"time":"13:30:00"}
    /// None    nothing: b is returned unchanged (the caller leaves the key
    ///         out).
    /// ```
    ///
    /// Strings are escaped as encoding/json escapes them without HTML
    /// escaping (cli.Marshal's setting): `"`, `\` and control characters, and
    /// invalid UTF-8 as U+FFFD. Object keys are in the order shown.
    pub fn append_json(&self, b: &mut String) {
        let key = match self.kind {
            ValueKind::None => return,
            ValueKind::Number => return append_number(b, self.num),
            ValueKind::Bool => return b.push_str(if self.bool { "true" } else { "false" }),
            ValueKind::String if self.text.starts_with('=') => "text",
            ValueKind::String => return append_json_string(b, &self.text),
            ValueKind::Error => "error",
            ValueKind::Date => "date",
            ValueKind::Time => "time",
        };
        b.extend(["{\"", key, "\":"]);
        append_json_string(b, &self.text);
        b.push('}');
    }

    /// MatchText is the text `find --view values` matches the query against
    /// (approved shape, docs/xlsx-contract-draft.md): the value as read
    /// prints it, without JSON quoting or object wrapping.
    ///
    /// ```text
    /// Number  FormatNumber ("1200", "0.5")
    /// String  Text (with its "=", if any)
    /// Bool    "true", "false"
    /// Error   Text ("#N/A")
    /// Date    Text ("2024-03-01T13:30:00")
    /// Time    Text ("13:30:00")
    /// None    "" (and find never matches a cell with no value)
    /// ```
    pub fn match_text(&self) -> Cow<'_, str> {
        match self.kind {
            ValueKind::Number => Cow::Owned(format_number(self.num)),
            ValueKind::String | ValueKind::Error | ValueKind::Date | ValueKind::Time => {
                Cow::Borrowed(&self.text)
            }
            ValueKind::Bool => Cow::Borrowed(if self.bool { "true" } else { "false" }),
            ValueKind::None => Cow::Borrowed(""),
        }
    }
}

/// View is the projection of read's cells (decision 2) and of find's
/// matching text.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct View(pub u8);

/// The views. ViewCells is the default of read; find takes ViewValues
/// (its default) and ViewFormulas only.
pub const VIEW_CELLS: View = View(0);

pub const VIEW_VALUES: View = View(1);

pub const VIEW_FORMULAS: View = View(2);

/// Views are the --view values of read, in help order.
pub static VIEWS: &'static [&'static str] = &["cells", "values", "formulas"];

/// ParseView maps a --view value to a View; ok is false for any other
/// string (the cli Enum check refuses those first).
pub fn parse_view(s: &str) -> Option<View> {
    match s {
        "cells" => Some(VIEW_CELLS),
        "values" => Some(VIEW_VALUES),
        "formulas" => Some(VIEW_FORMULAS),
        _ => None,
    }
}

impl View {
    /// String is the --view value.
    pub fn string(self) -> String {
        match VIEWS.get(self.0 as usize) {
            Some(v) => v.to_string(),
            None => format!("view({})", b'0'.wrapping_add(self.0) as char),
        }
    }
}

/// ArrayKind says what kind of multi-cell formula a cell anchors or
/// belongs to.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ArrayKind {
    #[default]
    NoArray = 0,
    Dynamic = 1,
    CSE = 2,
    DataTable = 3,
    UnknownArray = 4,
}

impl ArrayKind {
    /// Mark is the "array" member's value for k: "cse", "data_table", or ""
    /// when no "array" key is written (NoArray, Dynamic, UnknownArray).
    pub fn mark(self) -> &'static str {
        match self {
            ArrayKind::CSE => "cse",
            ArrayKind::DataTable => "data_table",
            ArrayKind::NoArray | ArrayKind::Dynamic | ArrayKind::UnknownArray => "",
        }
    }
}

/// Entry is one cell as read shows it, before the view is applied.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// Value is the stored value (the cached result for a formula cell),
    /// None when there is none.
    pub value: Value,
    /// Formula is the formula in Excel's display form with a leading "="
    /// (formula.Display of the stored text, a shared child's text written
    /// out by formula.Translate first). "" when the cell has no formula or
    /// its formula could not be derived (then a note says why).
    pub formula: String,
    /// Spill is set on a non-anchor member of an array formula, a dynamic
    /// spill or a data table: the anchor's sheet-qualified address
    /// ("Budget!A1").
    pub spill: String,
    /// Array is the kind of the array formula the cell anchors (Formula
    /// set, Spill empty) or belongs to (Spill set).
    pub array: ArrayKind,
}

impl Entry {
    /// Shown reports whether the entry has a key in view: whether
    /// AppendJSON writes anything.
    ///
    /// ```text
    /// ViewCells     a value, a formula or a spill mark
    /// ViewValues    a value
    /// ViewFormulas  a formula or a spill mark
    /// ```
    pub fn shown(&self, view: View) -> bool {
        let value = self.value.kind != ValueKind::None;
        let formula =
            !self.formula.is_empty() || !self.spill.is_empty() || !self.array.mark().is_empty();
        match view {
            VIEW_VALUES => value,
            VIEW_FORMULAS => formula,
            _ => value || formula,
        }
    }

    /// AppendJSON appends the entry's JSON form in view to b (nothing when
    /// !e.Shown(view)). The forms (decisions 2 and 8, and the approved shapes
    /// of docs/xlsx-contract-draft.md):
    ///
    /// ViewCells:
    ///
    /// ```text
    /// plain value            the Value form ("Item", 1200, {"date":...})
    /// formula                {"f":"=B2+C2","v":2400}, "v" left out when Value is None
    /// CSE or data-table      {"f":"=...","v":...,"array":"cse"} (or "data_table")
    ///   anchor
    /// member                 {"v":3,"spill":"Budget!A1"}, and "array":"cse" or
    ///                        "data_table" for those kinds; "v" left out when None
    /// ```
    ///
    /// ViewValues: the Value form only, for every kind of cell (members and
    /// anchors alike; no "spill" or "array").
    ///
    /// ViewFormulas: a formula as a JSON string ("=B2+C2"); a CSE or
    /// data-table anchor as {"f":"=...","array":"cse"}; a member as
    /// {"spill":"Budget!A1"} with "array" for those kinds (approved).
    ///
    /// An anchor whose formula was not derived (Formula "", a note says why)
    /// is written as its plain value in ViewCells, or as {"v":...,"array":...}
    /// when Array has a Mark; in ViewFormulas it is not shown unless Array has
    /// a Mark ({"array":"data_table"}).
    ///
    /// Keys are written in the order f, v, spill, array.
    pub fn append_json(&self, b: &mut String, view: View) {
        let mark = self.array.mark();
        let member = !self.spill.is_empty();
        let has_formula = !member && !self.formula.is_empty();
        // The value is written in ViewCells only.
        let has_value = view != VIEW_FORMULAS && self.value.kind != ValueKind::None;
        if view == VIEW_VALUES
            || view != VIEW_FORMULAS && !member && !has_formula && mark.is_empty()
        {
            return self.value.append_json(b);
        }
        if view == VIEW_FORMULAS && !member && mark.is_empty() {
            if has_formula {
                append_json_string(b, &self.formula);
            }
            return;
        }
        let mut sep = '{';
        let mut key = |b: &mut String, k: &str| {
            b.push(sep);
            b.extend(["\"", k, "\":"]);
            sep = ',';
        };
        if has_formula {
            key(b, "f");
            append_json_string(b, &self.formula);
        }
        if has_value {
            key(b, "v");
            self.value.append_json(b);
        }
        if member {
            key(b, "spill");
            append_json_string(b, &self.spill);
        }
        if !mark.is_empty() {
            key(b, "array");
            append_json_string(b, mark);
        }
        b.push('}');
    }
}

/// appendJSONString appends s as a JSON string, escaped as encoding/json
/// escapes it without HTML escaping (cli.Marshal's setting): `"`, `\` and
/// control characters, U+2028 and U+2029, and invalid UTF-8 as U+FFFD.
pub(crate) fn append_json_string(b: &mut String, s: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    b.push('"');
    let bytes = s.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        // U+2028 and U+2029 are E2 80 A8 and E2 80 A9.
        let n = match c {
            0x20.. if c != b'"' && c != b'\\' && c != 0xE2 => 0,
            0xE2 if bytes[i + 1] == 0x80 && matches!(bytes[i + 2], 0xA8 | 0xA9) => 3,
            0xE2 => 0,
            _ => 1,
        };
        if n == 0 {
            i += 1;
            continue;
        }
        b.push_str(&s[start..i]);
        match c {
            b'\\' => b.push_str("\\\\"),
            b'"' => b.push_str("\\\""),
            0x08 => b.push_str("\\b"),
            0x0C => b.push_str("\\f"),
            b'\n' => b.push_str("\\n"),
            b'\r' => b.push_str("\\r"),
            b'\t' => b.push_str("\\t"),
            0xE2 => b.push_str(if bytes[i + 2] == 0xA8 {
                "\\u2028"
            } else {
                "\\u2029"
            }),
            _ => {
                b.push_str("\\u00");
                b.push(HEX[(c >> 4) as usize] as char);
                b.push(HEX[(c & 0xF) as usize] as char);
            }
        }
        i += n;
        start = i;
    }
    b.push_str(&s[start..]);
    b.push('"');
}

/// Excel's limits on what a cell holds (§7a): text of at most MaxText
/// characters and formulas of at most MaxFormula, both counted in UTF-16
/// code units as Excel counts. A reader leaves a longer stored text or
/// formula out with a note instead of printing it: a file cannot hold one
/// Excel wrote, and one shared string of a megabyte referenced by every
/// cell would otherwise multiply into gigabytes of output (the corpus has
/// such a file, apache-poi poc-shared-strings.xlsx).
pub const MAX_TEXT: i64 = 32767;

pub const MAX_FORMULA: i64 = 8192;

/// TextLen is the length of s in UTF-16 code units, Excel's character
/// count. It stops counting past limit (returning limit+1) so a huge
/// string costs no more than the limit.
pub fn text_len(s: &str, limit: i64) -> i64 {
    let mut n = 0;
    for r in s.chars() {
        n += r.len_utf16() as i64;
        if n > limit {
            return limit + 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(num: f64) -> Value {
        Value {
            kind: ValueKind::Number,
            num,
            ..Default::default()
        }
    }

    fn text(kind: ValueKind, text: &str) -> Value {
        Value {
            kind,
            text: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn value_json() {
        use ValueKind::*;
        let yes = Value {
            kind: Bool,
            bool: true,
            ..Default::default()
        };
        for (v, json, matched) in [
            (num(1200.0), "1200", "1200"),
            (num(1e-7), "1e-7", "1e-7"),
            (text(String, "Item"), r#""Item""#, "Item"),
            (text(String, "=1+1"), r#"{"text":"=1+1"}"#, "=1+1"),
            (
                text(String, "a\"b\\c\n<&>\x01"),
                r#""a\"b\\c\n<&>\u0001""#,
                "a\"b\\c\n<&>\x01",
            ),
            (
                text(String, "\u{2028}é\u{2029}\u{2027}\t\r\x08\x0C\x7F"),
                "\"\\u2028é\\u2029\u{2027}\\t\\r\\b\\f\x7F\"",
                "\u{2028}é\u{2029}\u{2027}\t\r\x08\x0C\x7F",
            ),
            (text(String, ""), r#""""#, ""),
            (yes, "true", "true"),
            (text(Bool, ""), "false", "false"),
            (text(Error, "#N/A"), r##"{"error":"#N/A"}"##, "#N/A"),
            (
                text(Date, "2024-03-01"),
                r#"{"date":"2024-03-01"}"#,
                "2024-03-01",
            ),
            (
                text(Date, "2024-03-01T13:30:00"),
                r#"{"date":"2024-03-01T13:30:00"}"#,
                "2024-03-01T13:30:00",
            ),
            (text(Time, "13:30:00"), r#"{"time":"13:30:00"}"#, "13:30:00"),
            (Value::default(), "", ""),
        ] {
            let mut b = std::string::String::new();
            v.append_json(&mut b);
            assert_eq!(b, json, "{v:?}");
            assert!(
                json.is_empty() || gostd::json::valid(json.as_bytes()),
                "{json}"
            );
            assert_eq!(v.match_text(), matched, "{v:?}");
        }
    }

    #[test]
    fn entry_json() {
        use ArrayKind::*;
        let e = |value: Value, formula: &str, spill: &str, array| Entry {
            value,
            formula: formula.into(),
            spill: spill.into(),
            array,
        };
        let none = Value::default;
        let str_ = |s| text(ValueKind::String, s);
        // cells, values, formulas; "" is not shown.
        for (name, e, cells, values, formulas) in [
            ("plain", e(num(1.0), "", "", NoArray), "1", "1", ""),
            (
                "text",
                e(str_("x"), "", "", NoArray),
                r#""x""#,
                r#""x""#,
                "",
            ),
            (
                "formula",
                e(num(2400.0), "=B2+C2", "", NoArray),
                r#"{"f":"=B2+C2","v":2400}"#,
                "2400",
                r#""=B2+C2""#,
            ),
            (
                "formula no cache",
                e(none(), "=B2+C2", "", NoArray),
                r#"{"f":"=B2+C2"}"#,
                "",
                r#""=B2+C2""#,
            ),
            (
                "formula text value",
                e(str_("=x"), "=A1", "", NoArray),
                r#"{"f":"=A1","v":{"text":"=x"}}"#,
                r#"{"text":"=x"}"#,
                r#""=A1""#,
            ),
            (
                "dynamic anchor",
                e(num(1.0), "=SEQUENCE(3)", "", Dynamic),
                r#"{"f":"=SEQUENCE(3)","v":1}"#,
                "1",
                r#""=SEQUENCE(3)""#,
            ),
            (
                "dynamic member",
                e(num(2.0), "", "Budget!A1", Dynamic),
                r#"{"v":2,"spill":"Budget!A1"}"#,
                "2",
                r#"{"spill":"Budget!A1"}"#,
            ),
            (
                "member no value",
                e(none(), "", "Budget!A1", Dynamic),
                r#"{"spill":"Budget!A1"}"#,
                "",
                r#"{"spill":"Budget!A1"}"#,
            ),
            (
                "cse anchor",
                e(num(2.0), "=A1:B2*2", "", CSE),
                r#"{"f":"=A1:B2*2","v":2,"array":"cse"}"#,
                "2",
                r#"{"f":"=A1:B2*2","array":"cse"}"#,
            ),
            (
                "cse member",
                e(num(4.0), "", "'Q 1'!C1", CSE),
                r#"{"v":4,"spill":"'Q 1'!C1","array":"cse"}"#,
                "4",
                r#"{"spill":"'Q 1'!C1","array":"cse"}"#,
            ),
            (
                "data table anchor",
                e(num(5.0), "", "", DataTable),
                r#"{"v":5,"array":"data_table"}"#,
                "5",
                r#"{"array":"data_table"}"#,
            ),
            (
                "data table anchor f",
                e(num(5.0), "=TABLE(A1,B1)", "", DataTable),
                r#"{"f":"=TABLE(A1,B1)","v":5,"array":"data_table"}"#,
                "5",
                r#"{"f":"=TABLE(A1,B1)","array":"data_table"}"#,
            ),
            (
                "data table member",
                e(num(6.0), "", "S!H2", DataTable),
                r#"{"v":6,"spill":"S!H2","array":"data_table"}"#,
                "6",
                r#"{"spill":"S!H2","array":"data_table"}"#,
            ),
            (
                "unknown member",
                e(num(2.0), "", "S!K1", UnknownArray),
                r#"{"v":2,"spill":"S!K1"}"#,
                "2",
                r#"{"spill":"S!K1"}"#,
            ),
            (
                "anchor formula lost",
                e(num(1.0), "", "", CSE),
                r#"{"v":1,"array":"cse"}"#,
                "1",
                r#"{"array":"cse"}"#,
            ),
            (
                "anchor formula lost dynamic",
                e(num(1.0), "", "", Dynamic),
                "1",
                "1",
                "",
            ),
            ("empty", Entry::default(), "", "", ""),
        ] {
            for (view, want) in [
                (VIEW_CELLS, cells),
                (VIEW_VALUES, values),
                (VIEW_FORMULAS, formulas),
            ] {
                let mut b = String::new();
                e.append_json(&mut b, view);
                assert_eq!(b, want, "{name}, {}", view.string());
                assert_eq!(e.shown(view), !want.is_empty(), "{name}, {}", view.string());
            }
        }
    }

    #[test]
    fn views() {
        for v in [VIEW_CELLS, VIEW_VALUES, VIEW_FORMULAS] {
            assert_eq!(parse_view(&v.string()), Some(v));
        }
        assert_eq!(parse_view("Cells"), None);
        assert_eq!(View(3).string(), "view(3)");
    }

    #[test]
    fn text_length_stops_past_the_limit() {
        assert_eq!(text_len("aé\u{1F600}", 10), 4);
        assert_eq!(text_len("abcdef", 3), 4);
        assert_eq!(text_len("ab\u{1F600}", 3), 4);
    }
}
