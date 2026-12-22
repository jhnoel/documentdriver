use gostd::strconv;
use xlsx_model::{MAX_FORMULA, MAX_TEXT};

/// ValueKind is the form of a plan's cell value (docs/xlsx-contract-draft.md,
/// §7a; `xlsx help values`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ValueKind {
    #[default]
    Empty = 0,
    Number = 1,
    String = 2,
    Bool = 3,
    Error = 4,
    Date = 5,
    DateTime = 6,
    Time = 7,
    Formula = 8,
}

/// CellValue is one plan cell value.
///
///   - Number: Num. String, Error, Formula: Text. Bool: Bool.
///   - Date, DateTime, Time: Text, the ISO text as written; the writer
///     converts it to a serial in the workbook's date system with
///     numfmt.ToSerial.
///
/// Decoding rules (chunk K1), all invalid_operation at the value's path
/// unless said otherwise:
///   - A JSON type that is not a value form (a list, an object with a
///     key other than text, error, date or time, or with more than one
///     key) is invalid_plan.
///   - Text longer than model.MaxText UTF-16 units, a formula longer
///     than model.MaxFormula, a formula that does not pass
///     formula.Validate after formula.Store, a formula Store refuses (a
///     spill reference "A1#"), a formula calling a function
///     formula.IsDynamicArray says spills (decision 8: new spill formulas
///     are refused), an unknown error literal, and a date or time that is
///     not a real calendar date or clock time from 1900-03-01 (the 1900
///     system's first unambiguous day) to 9999-12-31, or not in exactly
///     the forms above.
///   - "=" alone is refused (an empty formula).
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct CellValue {
    #[tag(go = "Kind")]
    pub kind: ValueKind,
    #[tag(go = "Num")]
    pub num: f64,
    #[tag(go = "Text")]
    pub text: String,
    #[tag(go = "Bool")]
    pub bool: bool,
}

impl CellValue {
    /// DecodePlan implements cli.PlanDecoder: one value (cell.set's value,
    /// one element of range.set's values). null is refused here by the
    /// shared decoder before it reaches this method.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        *self = CellValue::default();
        match decode_cell_value(v, path, d) {
            Ok(Some(c)) => *self = c,
            Ok(None) => {} // the decoder has the fault
            Err((code, message)) => d.fail(code, path, v, message),
        }
    }
}

/// Fault is what is wrong with a value: the error code and the message.
type Fault = (&'static str, String);

/// decode_cell_value is the value v writes, None when its fault was
/// reported to d.
fn decode_cell_value(
    v: &cli::Value,
    path: &str,
    d: &mut cli::Decoder,
) -> std::result::Result<Option<CellValue>, Fault> {
    let plan = |m: &str| (cli::CODE_INVALID_PLAN, m.to_string());
    let operation = |m: &str| (cli::CODE_INVALID_OPERATION, m.to_string());
    let text = |s: &str| {
        if utf16_len(s) > MAX_TEXT {
            Err(operation("text exceeds the cell limit"))
        } else {
            Ok(Some(str(s)))
        }
    };
    match v.kind {
        cli::Kind::Number => match strconv::parse_float(&v.num, 64) {
            Ok(n) => Ok(Some(num(n))),
            Err(_) => Err(plan("number is out of range")),
        },
        cli::Kind::Bool => Ok(Some(boolean(v.bool))),
        cli::Kind::String => {
            let Some(formula) = v.str.strip_prefix('=') else {
                return text(&v.str);
            };
            if utf16_len(formula) > MAX_FORMULA || formula.is_empty() {
                return Err(operation("invalid formula length"));
            }
            // A text value stores such characters as _xHHHH_; a formula
            // refuses them (whether Excel reads the escape in <f> is
            // unverified).
            if !d.xml_text(v, path, "the formula") {
                return Ok(None);
            }
            let stored = xlsx_formula::store(formula).map_err(|e| operation(&e.to_string()))?;
            xlsx_formula::validate(&stored).map_err(|e| operation(&e.to_string()))?;
            if xlsx_formula::spills(&stored).is_some() {
                return Err(operation("dynamic array formulas are not supported"));
            }
            Ok(Some(fx(formula)))
        }
        cli::Kind::Object => {
            let [m] = v.members.as_slice() else {
                return Err(plan("expected one string-valued cell value key"));
            };
            if m.value.kind != cli::Kind::String {
                return Err(plan("expected one string-valued cell value key"));
            }
            let s = m.value.str.as_str();
            match m.key.as_str() {
                "text" => text(s),
                "error" => match s {
                    "#NULL!" | "#DIV/0!" | "#VALUE!" | "#REF!" | "#NAME?" | "#NUM!" | "#N/A"
                    | "#GETTING_DATA" => Ok(Some(err(s))),
                    _ => Err(operation("unknown error literal")),
                },
                key @ ("date" | "time") => {
                    let date = key == "date";
                    let layout = match s.len() {
                        _ if !date => "15:04:05",
                        10 => "2006-01-02",
                        _ => "2006-01-02T15:04:05",
                    };
                    let real = gostd::time::parse(layout, s).is_ok_and(|t| t.format(layout) == s);
                    if !real
                        || (date && &s.as_bytes()[..s.len().min(10)] < b"1900-03-01".as_slice())
                    {
                        return Err(operation("invalid date or time"));
                    }
                    Ok(Some(if date { date_of(s) } else { time_of(s) }))
                }
                _ => Err(plan("unknown cell value key")),
            }
        }
        _ => Err(plan("expected a cell value")),
    }
}

/// utf16_len is the length of s in UTF-16 units.
fn utf16_len(s: &str) -> i64 {
    s.encode_utf16().count() as i64
}

/// Grid is range.set's values: rows of values, top row first. Every row
/// has the same length; there is at least one row and one column.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct Grid(pub Vec<Vec<CellValue>>);

impl Grid {
    /// DecodePlan implements cli.PlanDecoder: a list of lists of values, in
    /// which null is the one switch point between the two owner-decided forms
    /// (decodeNull). A ragged grid (rows of different lengths) and an empty
    /// grid or row are invalid_operation at values (or values[i]).
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        self.0.clear();
        if v.kind != cli::Kind::Array {
            d.fail(cli::CODE_INVALID_PLAN, path, v, "expected a list of rows");
            return;
        }
        if v.items.is_empty() {
            d.fail(
                cli::CODE_INVALID_OPERATION,
                path,
                v,
                "grid must have at least one row",
            );
            return;
        }
        let mut grid = Vec::with_capacity(v.items.len());
        let mut width = None;
        for (i, row) in v.items.iter().enumerate() {
            let row_path = cli::index(path, i as i64);
            if row.kind != cli::Kind::Array {
                d.fail(
                    cli::CODE_INVALID_PLAN,
                    &row_path,
                    &**row,
                    "expected a list of values",
                );
                grid.push(Vec::new());
                continue;
            }
            if row.items.is_empty() {
                d.fail(
                    cli::CODE_INVALID_OPERATION,
                    &row_path,
                    &**row,
                    "row must not be empty",
                );
            } else if width.is_some_and(|w| w != row.items.len()) {
                d.fail(
                    cli::CODE_INVALID_OPERATION,
                    &row_path,
                    &**row,
                    "grid rows must have the same length",
                );
            }
            width.get_or_insert(row.items.len());
            let mut cells = Vec::with_capacity(row.items.len());
            for (j, item) in row.items.iter().enumerate() {
                let item_path = cli::index(&row_path, j as i64);
                let mut cell = CellValue::default();
                if item.kind == cli::Kind::Null {
                    cell = decode_null(item, &item_path, d).unwrap_or_default();
                } else {
                    cell.decode_plan(item, &item_path, d);
                }
                cells.push(cell);
            }
            grid.push(cells);
        }
        self.0 = grid;
    }
}

/// EmptyFromNull is the single switch point of the owner's decision on
/// empty cells in range.set (signed off 2026-11-14): null leaves the cell
/// empty (ValueKind Empty) and "" writes an empty string. Were it false,
/// "" would leave the cell empty and null would be refused, as the first
/// draft had it.
pub const EMPTY_FROM_NULL: bool = true;

/// decodeNull is the value range.set's null decodes to: Empty when
/// EmptyFromNull, else an invalid_plan fault ("null is not a value").
pub(crate) fn decode_null(v: &cli::Value, path: &str, d: &mut cli::Decoder) -> Option<CellValue> {
    if EMPTY_FROM_NULL {
        return Some(null());
    }
    d.fail(
        cli::CODE_INVALID_PLAN,
        path,
        v,
        "null is not a value; leave the field out",
    );
    None
}

/// Num is a Number value. Num, Str, Boolean, Err, DateOf, TimeOf, Fx and
/// Null build values for tests and NewPlan (no checks: decoding checks
/// plans from JSON).
pub fn num(f: f64) -> CellValue {
    CellValue {
        kind: ValueKind::Number,
        num: f,
        ..CellValue::default()
    }
}

/// Str is a String value.
pub fn str(s: &str) -> CellValue {
    CellValue {
        kind: ValueKind::String,
        text: s.into(),
        ..CellValue::default()
    }
}

/// Boolean is a Bool value.
pub fn boolean(b: bool) -> CellValue {
    CellValue {
        kind: ValueKind::Bool,
        bool: b,
        ..CellValue::default()
    }
}

/// Err is an Error value.
pub fn err(lit: &str) -> CellValue {
    CellValue {
        kind: ValueKind::Error,
        text: lit.into(),
        ..CellValue::default()
    }
}

/// DateOf is a Date ("2024-03-01") or DateTime ("2024-03-01T13:30:00")
/// value.
pub fn date_of(s: &str) -> CellValue {
    let kind = if s.len() > "2006-01-02".len() {
        ValueKind::DateTime
    } else {
        ValueKind::Date
    };
    CellValue {
        kind,
        text: s.into(),
        ..CellValue::default()
    }
}

/// TimeOf is a Time value ("13:30:00").
pub fn time_of(s: &str) -> CellValue {
    CellValue {
        kind: ValueKind::Time,
        text: s.into(),
        ..CellValue::default()
    }
}

/// Fx is a Formula value; the text may start with "=".
pub fn fx(s: &str) -> CellValue {
    CellValue {
        kind: ValueKind::Formula,
        text: s.strip_prefix('=').unwrap_or(s).into(),
        ..CellValue::default()
    }
}

/// Null is the Empty value (range.set's null).
pub fn null() -> CellValue {
    CellValue::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn decode(json: &str) -> std::result::Result<CellValue, Box<cli::Error>> {
        let v = cli::parse_json(json.as_bytes()).unwrap();
        let mut d = cli::Decoder::new(json.as_bytes());
        let mut got = CellValue::default();
        got.decode_plan(&v, "value", &mut d);
        d.errs()
            .first()
            .cloned()
            .map_or(Ok(got), |err| Err(Box::new(err)))
    }

    #[test]
    fn value_forms() {
        for (json, want) in [
            ("1200", num(1200.0)),
            ("-3e-7", num(-3e-7)),
            (r#""Item""#, str("Item")),
            (r#""""#, str("")),
            (r#"{"text":"=literal"}"#, str("=literal")),
            ("true", boolean(true)),
            (r##"{"error":"#N/A"}"##, err("#N/A")),
            (r#"{"date":"2024-03-01"}"#, date_of("2024-03-01")),
            (
                r#"{"date":"2024-03-01T13:30:00"}"#,
                date_of("2024-03-01T13:30:00"),
            ),
            (r#"{"time":"13:30:00"}"#, time_of("13:30:00")),
            (r#""=B2+C2""#, fx("B2+C2")),
        ] {
            assert_eq!(decode(json).unwrap(), want, "{json}");
        }
    }

    #[test]
    fn value_refusals() {
        use cli::{CODE_INVALID_OPERATION, CODE_INVALID_PLAN};
        for (json, code) in [
            ("[1]", CODE_INVALID_PLAN),
            (r##"{"text":"a","error":"#N/A"}"##, CODE_INVALID_PLAN),
            (r#"{"colour":"red"}"#, CODE_INVALID_PLAN),
            (r#"{"text":5}"#, CODE_INVALID_PLAN),
            ("1e9999", CODE_INVALID_PLAN),
            (r##"{"error":"#OOPS"}"##, CODE_INVALID_OPERATION),
            (r##"{"error":"#n/a"}"##, CODE_INVALID_OPERATION),
            (r##"{"error":"#SPILL!"}"##, CODE_INVALID_OPERATION),
            (r#"{"date":"2024-02-30"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":"1900-02-28"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":"2023-02-29"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":"2024-13-01"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":"2024-03-01T24:00:00"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":"2024-03-01 13:30:00"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":"2024-03-01T13:30"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":"2024-03-01T13:30:00Z"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":"ééééé"}"#, CODE_INVALID_OPERATION),
            (r#"{"date":""}"#, CODE_INVALID_OPERATION),
            (r#"{"time":"24:00:00"}"#, CODE_INVALID_OPERATION),
            (r#"{"time":"13:30"}"#, CODE_INVALID_OPERATION),
            (r#"{"time":"01:02:03.1"}"#, CODE_INVALID_OPERATION),
            (r#""=""#, CODE_INVALID_OPERATION),
            (r#""=SUM(1""#, CODE_INVALID_OPERATION),
            (r#""=SEQUENCE(3)""#, CODE_INVALID_OPERATION),
            (r##""=A1#""##, CODE_INVALID_OPERATION),
        ] {
            assert_eq!(decode(json).unwrap_err().code, code, "{json}");
        }
    }

    #[test]
    fn value_limits() {
        let quoted = |s: String| format!("\"{s}\"");
        let text = "a".repeat(32767);
        let formula = format!("={}1", "1+".repeat(4095));
        assert!(decode(&quoted(text.clone())).is_ok());
        assert!(decode(&quoted(text + "a")).is_err());
        assert!(decode(&quoted("\u{1F600}".repeat(16384))).is_err());
        assert!(decode(&quoted(formula.clone())).is_ok());
        assert!(decode(&quoted(formula + "+1")).is_err());
        for date in [
            "1900-03-01",
            "9999-12-31",
            "9999-12-31T23:59:59",
            "2024-02-29",
        ] {
            assert!(decode(&format!(r#"{{"date":"{date}"}}"#)).is_ok(), "{date}");
        }
    }

    #[test]
    fn grid() {
        let json = br#"[[null,""],[1,true]]"#;
        let v = cli::parse_json(json).unwrap();
        let mut d = cli::Decoder::new(json);
        let mut g = Grid::default();
        g.decode_plan(&v, "values", &mut d);
        assert!(d.errs().is_empty());
        assert_eq!(g.0, [[null(), str("")], [num(1.0), boolean(true)]]);
    }
}
