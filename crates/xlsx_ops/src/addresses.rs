use gostd::ErrorValue;
use xlsx_formula::RangeKind;
use xlsx_model::{REF_NAME, REF_RANGE, REF_SHEET, REF_TABLE};

/// CellAddress is one cell: "Budget!B2".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CellAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "Row")]
    pub row: i64,
    #[tag(go = "Col")]
    pub col: i64,
}

/// RangeAddress is a cell, an area, whole rows or whole columns:
/// "Budget!B2", "Budget!A1:D10", "Budget!5:7", "Budget!C:E". R1..C2 are
/// its bounds (whole rows cover every column, whole columns every row).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "Kind")]
    pub kind: xlsx_formula::RangeKind,
    #[tag(go = "Single")]
    pub single: bool,
    #[tag(go = "R1")]
    pub r1: i64,
    #[tag(go = "C1")]
    pub c1: i64,
    #[tag(go = "R2")]
    pub r2: i64,
    #[tag(go = "C2")]
    pub c2: i64,
}

/// RowsAddress is a run of whole rows: "Budget!5:7" ("Budget!5:5" for
/// one).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RowsAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "From")]
    pub from: i64,
    #[tag(go = "To")]
    pub to: i64,
}

/// ColsAddress is a run of whole columns: "Budget!C:E".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ColsAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "From")]
    pub from: i64,
    #[tag(go = "To")]
    pub to: i64,
}

/// TextScope is where text.replace looks: a range (as RangeAddress), a
/// whole sheet ("sheet:Budget", Whole) or every worksheet ("document").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextScope {
    #[tag(embed)]
    pub range_address: RangeAddress,
    #[tag(go = "Whole")]
    pub whole: bool,
    #[tag(go = "Document")]
    pub document: bool,
}

/// In every address "$name" can stand for the sheet, unquoted: the one an
/// earlier operation of the plan made with `as`. The sheet field then holds
/// "$name" until resolve_aliases puts the sheet's name there.
///
/// SheetAddress is a sheet: "sheet:Budget", or "$name", an earlier
/// sheet.add's `as` (Alias set until the runner resolves it).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SheetAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Name")]
    pub name: String,
    #[tag(go = "Alias")]
    pub alias: String,
}

/// NameAddress is a defined name: "name:Tax_Rate" (workbook scope) or
/// "name:Budget!Local" (Sheet the scope).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct NameAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Name")]
    pub name: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
}

/// NameScope is a defined name's scope: "document", or "sheet:Budget".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct NameScope {
    #[tag(go = "Raw")]
    pub raw: String,
    /// "" for workbook scope
    #[tag(go = "Sheet")]
    pub sheet: String,
}

/// Position is before or after, for insert ops.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct Position(pub String);

/// The positions.
pub const BEFORE: &str = "before";
pub const AFTER: &str = "after";

/// is_alias says s is $name alone, the sheet an earlier operation made.
fn is_alias(s: &str) -> bool {
    s.strip_prefix('$').is_some_and(cli::valid_alias)
}

/// addressString returns v's string, or records invalid_plan.
pub(crate) fn address_string(d: &mut cli::Decoder, v: &cli::Value, path: &str) -> Option<String> {
    if v.kind != cli::Kind::String {
        d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            format!("expected an address string, found {}", v.kind),
        );
        return None;
    }
    Some(v.str.clone())
}

/// badAddress records invalid_operation for an address.
pub(crate) fn bad_address(
    d: &mut cli::Decoder,
    v: &cli::Value,
    path: &str,
    err: Option<&gostd::Error>,
    want: &str,
) {
    let msg = match err {
        Some(e) => e
            .with_as(|ae: &xlsx_model::AddressError| ae.message())
            .unwrap_or_else(|| e.to_string()),
        None => format!("expected {want}"),
    };
    let hint = match xlsx_model::quoted_form(&v.str) {
        Some(form) => format!("write {form}"),
        None => format!("write {want}"),
    };
    d.add(
        cli::Error::new(cli::CODE_INVALID_OPERATION, path, msg).with_hint(hint),
        v,
    );
}

/// address_error is a *model.AddressError about input.
pub(crate) fn address_error(input: &str, reason: impl Into<String>) -> gostd::Error {
    gostd::Error::of(xlsx_model::AddressError {
        input: input.into(),
        reason: reason.into(),
    })
}

/// parseRange parses a sheet-qualified range of the kinds allowed.
pub(crate) fn parse_range(s: &str) -> std::result::Result<xlsx_model::Ref, gostd::Error> {
    let r = xlsx_model::parse_ref(s)?;
    if r.kind != REF_RANGE {
        return Err(address_error(s, "not a range"));
    }
    Ok(r)
}

impl CellAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        match parse_range(&s) {
            Ok(r) if r.range.kind == RangeKind::Cells && r.range.single => {
                *self = CellAddress {
                    raw: s,
                    sheet: r.sheet,
                    row: r.range.from.row,
                    col: r.range.from.col,
                }
            }
            r => bad_address(
                d,
                v,
                path,
                r.err().as_ref(),
                "one sheet-qualified cell, such as Budget!B2",
            ),
        }
    }
}

impl RangeAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        match parse_range(&s) {
            Ok(r) => *self = range_of(&s, &r),
            r => bad_address(
                d,
                v,
                path,
                r.err().as_ref(),
                "a sheet-qualified range, such as Budget!A1:D10",
            ),
        }
    }
}

/// rangeOf builds a RangeAddress from raw text s and parsed reference r.
pub(crate) fn range_of(s: &str, r: &xlsx_model::Ref) -> RangeAddress {
    let (r1, c1, r2, c2) = r.range.bounds();
    RangeAddress {
        raw: s.into(),
        sheet: r.sheet.clone(),
        kind: r.range.kind,
        single: r.range.single,
        r1,
        c1,
        r2,
        c2,
    }
}

/// whole_sheet is the TextScope of the whole sheet named sheet, written s.
pub(crate) fn whole_sheet(s: &str, sheet: &str) -> TextScope {
    let (r2, c2) = (xlsx_formula::MAX_ROWS, xlsx_formula::MAX_COLS);
    let range_address = RangeAddress {
        raw: s.into(),
        sheet: sheet.into(),
        kind: RangeKind::Cells,
        single: false,
        r1: 1,
        c1: 1,
        r2,
        c2,
    };
    TextScope {
        range_address,
        whole: true,
        document: false,
    }
}

/// one_line is s, or for one row or column of a sheet given once (Budget!5),
/// the row or column as a range (Budget!5:5): digit tells the characters of
/// its number or letters.
fn one_line(s: String, digit: fn(&u8) -> bool) -> String {
    match s.rsplit_once('!') {
        Some((_, line)) if !line.is_empty() && line.as_bytes().iter().all(digit) => {
            format!("{s}:{line}")
        }
        _ => s,
    }
}

/// Records that v gives cells of sheet where whole rows or columns are
/// wanted: the hint is the address of those from the first of lines to the
/// last.
fn cells_for_lines(
    d: &mut cli::Decoder,
    v: &cli::Value,
    path: &str,
    want: &str,
    sheet: &str,
    lines: [String; 2],
) {
    let message = format!("expected sheet-qualified whole {want}");
    let err = cli::Error::new(cli::CODE_INVALID_OPERATION, path, message);
    let address = xlsx_formula::sheet_prefix(sheet, "") + &lines.join(":");
    d.add(err.with_hint(format!("write {address}")), v);
}

impl RowsAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        let s = one_line(s, u8::is_ascii_digit);
        match parse_range(&s) {
            Ok(r) if r.range.kind == RangeKind::Cells => {
                let (from, _, to, _) = r.range.bounds();
                let want = "rows, such as Budget!5:7 (Budget!5:5 for one)";
                let lines = [from, to].map(|n| n.to_string());
                cells_for_lines(d, v, path, want, &r.sheet, lines);
            }
            Ok(r) if r.range.kind == RangeKind::Rows => {
                let (from, _, to, _) = r.range.bounds();
                *self = RowsAddress {
                    raw: s,
                    sheet: r.sheet,
                    from,
                    to,
                };
            }
            r => bad_address(
                d,
                v,
                path,
                r.err().as_ref(),
                "sheet-qualified whole rows, such as Budget!5:7 (Budget!5:5 for one)",
            ),
        }
    }
}

impl ColsAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        let s = one_line(s, u8::is_ascii_alphabetic);
        match parse_range(&s) {
            Ok(r) if r.range.kind == RangeKind::Cells => {
                let (_, from, _, to) = r.range.bounds();
                let want = "columns, such as Budget!C:E (Budget!C:C for one)";
                let lines = [from, to].map(xlsx_formula::column_name);
                cells_for_lines(d, v, path, want, &r.sheet, lines);
            }
            Ok(r) if r.range.kind == RangeKind::Cols => {
                let (_, from, _, to) = r.range.bounds();
                *self = ColsAddress {
                    raw: s,
                    sheet: r.sheet,
                    from,
                    to,
                };
            }
            r => bad_address(
                d,
                v,
                path,
                r.err().as_ref(),
                "sheet-qualified whole columns, such as Budget!C:E (Budget!C:C for one)",
            ),
        }
    }
}

impl TextScope {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        if s == "document" || s == "workbook" {
            *self = TextScope {
                document: true,
                ..whole_sheet("document", "")
            };
            return;
        }
        if is_alias(&s) {
            *self = whole_sheet(&s, &s);
            return;
        }
        match xlsx_model::parse_ref(&s) {
            Ok(r) if r.kind == REF_SHEET => *self = whole_sheet(&s, &r.sheet),
            Ok(r) if r.kind == REF_RANGE => {
                *self = TextScope {
                    range_address: range_of(&s, &r),
                    ..TextScope::default()
                }
            }
            r => bad_address(
                d,
                v,
                path,
                r.err().as_ref(),
                "a sheet-qualified range, a sheet or \"document\", such as Budget!A1:D10 or sheet:Budget",
            ),
        }
    }
}

impl SheetAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        if let Some(name) = s.strip_prefix('$') {
            if !cli::valid_alias(name) {
                bad_address(
                    d,
                    v,
                    path,
                    None,
                    "an alias $name, the name letters, digits, _ and -",
                );
                return;
            }
            *self = SheetAddress {
                alias: name.into(),
                raw: s,
                name: String::new(),
            };
            return;
        }
        let s = xlsx_model::sheet_written(&s).map_or(s, |name| xlsx_model::sheet_id(&name));
        match xlsx_model::parse_ref(&s) {
            Ok(r) if r.kind == REF_SHEET => {
                *self = SheetAddress {
                    raw: s,
                    name: r.sheet,
                    alias: String::new(),
                }
            }
            r => bad_address(
                d,
                v,
                path,
                r.err().as_ref(),
                "a sheet, such as sheet:Budget, or $name",
            ),
        }
    }
}

impl NameAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        match xlsx_model::parse_ref(&s) {
            Ok(r) if r.kind == REF_NAME => {
                *self = NameAddress {
                    // As read shows it; an alias is resolved later.
                    raw: match s.starts_with("name:$") {
                        true => s,
                        false => xlsx_model::name_id(&r.sheet, &r.name),
                    },
                    name: r.name,
                    sheet: r.sheet,
                }
            }
            r => bad_address(
                d,
                v,
                path,
                r.err().as_ref(),
                "a defined name, such as name:Tax_Rate or name:Budget!Local",
            ),
        }
    }
}

impl NameScope {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        if s == "document" || s == "workbook" {
            *self = NameScope {
                raw: "document".into(),
                sheet: String::new(),
            };
            return;
        }
        if is_alias(&s) {
            *self = NameScope {
                sheet: s.clone(),
                raw: s,
            };
            return;
        }
        match xlsx_model::parse_ref(&s) {
            Ok(r) if r.kind == REF_SHEET => {
                *self = NameScope {
                    raw: s,
                    sheet: r.sheet,
                }
            }
            r => bad_address(
                d,
                v,
                path,
                r.err().as_ref(),
                "\"document\" or a sheet, such as sheet:Budget",
            ),
        }
    }
}

impl Position {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        cli::decode_enum(d, v, path, &["before", "after"], self);
    }
}

/// TableAddress is a table by its name: "table:Sales" (matched against
/// the workbook ignoring case when the op runs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TableAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Name")]
    pub name: String,
}

impl TableAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        match xlsx_model::parse_ref(&s) {
            Ok(r) if r.kind == REF_TABLE => {
                *self = TableAddress {
                    raw: s,
                    name: r.name,
                }
            }
            r => bad_address(d, v, path, r.err().as_ref(), "a table, such as table:Sales"),
        }
    }
}
