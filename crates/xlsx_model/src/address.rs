use gostd::unicode::utf8;
use std::fmt::Write;
use xlsx_formula::{append_column_name, sheet_prefix};

/// RefKind is the kind of address `read --range` and `read --sheet` take
/// (docs/xlsx-contract-draft.md, §6).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RefKind(pub u8);

/// RefSheet is "sheet:Budget": a whole sheet by its stored name.
pub const REF_SHEET: RefKind = RefKind(1);

/// RefRange is a sheet-qualified A1 range: a cell ("Budget!B2"), an
/// area ("Budget!A1:D10"), whole rows ("Budget!5:7") or whole columns
/// ("Budget!C:E").
pub const REF_RANGE: RefKind = RefKind(2);

/// RefName is a defined name: "name:Tax_Rate" (workbook scope) or
/// "name:Budget!Local" (scoped to sheet Budget).
pub const REF_NAME: RefKind = RefKind(3);

/// RefTable is "table:Sales": a table by its name (displayName).
pub const REF_TABLE: RefKind = RefKind(4);

/// RefTableColumn is "table:Sales/column:Amount": the data rows of one
/// table column.
pub const REF_TABLE_COLUMN: RefKind = RefKind(5);

/// Ref is a parsed address. Which fields are set depends on Kind:
///
///   - RefSheet: Sheet.
///   - RefRange: Sheet and Range. Range never carries "$" flags, and an
///     area is normalised so that From is its top-left and To its
///     bottom-right cell ("Budget!B2:A1" parses as A1:B2); Single is set
///     for a lone cell. Rows and Cols ranges are normalised likewise.
///   - RefName: Name, and Sheet when the name is sheet-scoped ("" for
///     workbook scope).
///   - RefTable: Name (the table).
///   - RefTableColumn: Name (the table) and Column.
///
/// Sheet is always the unquoted, unescaped sheet name ("Bob's", not
/// "'Bob”s'"). Names, tables, columns and sheets are matched against the
/// workbook ignoring case (Excel's rule) by the caller, not here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ref {
    pub kind: RefKind,
    pub sheet: String,
    pub range: xlsx_formula::Range,
    pub name: String,
    pub column: String,
}

/// AddressError is why an address was refused: the input and one
/// sentence. The caller maps it to invalid_operation with the flag as the
/// path (`--range`, `--sheet`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AddressError {
    pub input: String,
    pub reason: String,
}

impl gostd::ErrorValue for AddressError {
    fn message(&self) -> String {
        format!("address {}: {}", quote_for_error(&self.input), self.reason)
    }
}

/// quoteForError writes s in double quotes for an error message, cut to
/// 80 bytes so an attacker-sized flag does not fill the errors object.
pub(crate) fn quote_for_error(s: &str) -> String {
    if s.len() > 80 {
        return format!("\"{}...\"", utf8::lossy(&s.as_bytes()[..80]));
    }
    format!("\"{s}\"")
}

/// ParseRef parses an address for `read --range`: a sheet-qualified range
/// (RefRange), "name:..." (RefName), "table:..." (RefTable) or
/// "table:T/column:C" (RefTableColumn). "sheet:..." is also accepted
/// (RefSheet), so `--range sheet:Budget` reads the sheet's used range as
/// `--sheet` does.
///
/// Rules (signed off 2026-11-14, decision 10):
///
///   - A range is always sheet-qualified: "A1" alone is refused.
///   - The sheet is written bare when formula.NeedsQuote(name) is false
///     ("Budget!A1"), else in single quotes with "”" for a quote
///     ("'Q1 Budget'!A1", "'Bob”s'!A1"). A quoted name that does not need
///     quotes is accepted too ("'Budget'!A1"), and a bare one that does
///     when it holds no blank ("Tab1!A1"). A bare name with a blank
///     ("Q1 Budget!A1"), an empty name, an unterminated or badly
///     escaped quote, and a 3-D span ("Jan:Mar!A1") are refused.
///   - The part after the last "!" outside quotes is parsed with
///     formula.ParseRange. "$" anywhere in it is refused ("$ is not
///     accepted: write Budget!A1"), as are R1C1 forms ("R1C1", "R[1]C"),
///     a workbook prefix ("[1]Budget!A1"), a mixed range ("A1:C") and
///     anything past row 1,048,576 or column XFD.
///   - "name:" is followed by a name, optionally prefixed by a sheet and
///     "!" in the same quoting as a range ("name:'Q1 Budget'!Local").
///     The name itself is not validated beyond being non-empty and
///     holding no "!"; the workbook lookup decides.
///   - "table:" is followed by a non-empty table name; "/column:" and a
///     non-empty column name may follow (the first "/column:" splits).
///   - Leading or trailing spaces anywhere are refused; nothing is
///     trimmed.
///
/// The error is an *AddressError.
pub fn parse_ref(s: &str) -> std::result::Result<Ref, gostd::Error> {
    if s.is_empty() {
        return Err(address_err(s, "no address"));
    }
    check_edges(s, s)?;
    if let Some(name) = s.strip_prefix("sheet:") {
        if name.is_empty() {
            return Err(address_err(s, "sheet: needs a sheet name"));
        }
        check_edges(name, s)?;
        return Ok(Ref {
            kind: REF_SHEET,
            sheet: name.into(),
            ..Default::default()
        });
    }
    if let Some(rest) = s.strip_prefix("name:") {
        return parse_name_ref(rest, s);
    }
    if let Some(rest) = s.strip_prefix("table:") {
        return parse_table_ref(rest, s);
    }
    parse_range_ref(s)
}

/// addressErr is the error ParseRef and ParseSheet return.
pub(crate) fn address_err(input: &str, reason: &str) -> gostd::Error {
    gostd::Error::of(AddressError {
        input: input.into(),
        reason: reason.into(),
    })
}

/// check_edges refuses a part of input with a space at either end.
fn check_edges(part: &str, input: &str) -> std::result::Result<(), gostd::Error> {
    if part.starts_with(' ') || part.ends_with(' ') {
        return Err(address_err(
            input,
            "leading or trailing spaces are not accepted",
        ));
    }
    Ok(())
}

/// parseNameRef parses what follows "name:": a name, optionally prefixed
/// by a sheet and "!".
pub(crate) fn parse_name_ref(rest: &str, input: &str) -> std::result::Result<Ref, gostd::Error> {
    let (sheet, name) = split_sheet(rest, input)?;
    if name.is_empty() {
        return Err(address_err(input, "name: needs a name"));
    }
    check_edges(name, input)?;
    Ok(Ref {
        kind: REF_NAME,
        sheet,
        name: name.into(),
        ..Default::default()
    })
}

/// parseTableRef parses what follows "table:": a name, optionally followed
/// by the first "/column:" and a column name.
pub(crate) fn parse_table_ref(rest: &str, input: &str) -> std::result::Result<Ref, gostd::Error> {
    let (name, col) = match rest.split_once("/column:") {
        Some((name, col)) => (name, Some(col)),
        None => (rest, None),
    };
    if name.is_empty() {
        return Err(address_err(input, "table: needs a table name"));
    }
    check_edges(name, input)?;
    let Some(col) = col else {
        return Ok(Ref {
            kind: REF_TABLE,
            name: name.into(),
            ..Default::default()
        });
    };
    if col.is_empty() {
        return Err(address_err(input, "/column: needs a column name"));
    }
    check_edges(col, input)?;
    Ok(Ref {
        kind: REF_TABLE_COLUMN,
        name: name.into(),
        column: col.into(),
        ..Default::default()
    })
}

/// parseRangeRef parses a sheet-qualified A1 range.
pub(crate) fn parse_range_ref(s: &str) -> std::result::Result<Ref, gostd::Error> {
    let Some(i) = last_bang(s) else {
        return Err(address_err(
            s,
            "a range must be sheet-qualified, like Budget!A1",
        ));
    };
    let sheet = parse_sheet_part(&s[..i], s)?;
    let body = &s[i + 1..];
    if body.contains('$') {
        return Err(address_err(
            s,
            &format!("$ is not accepted: write {}A1", &s[..=i]),
        ));
    }
    let Some(r) = xlsx_formula::parse_range(body) else {
        return Err(address_err(s, "the range part is not an A1 range"));
    };
    Ok(Ref {
        kind: REF_RANGE,
        sheet,
        range: r.normalized(),
        ..Default::default()
    })
}

/// splitSheet splits rest at the last "!" outside single quotes into the
/// sheet part (unquoted and unescaped) and the body after it. When there
/// is no "!", sheet is "" and body is rest.
pub(crate) fn split_sheet<'a>(
    rest: &'a str,
    input: &str,
) -> std::result::Result<(String, &'a str), gostd::Error> {
    match last_bang(rest) {
        None => Ok((String::new(), rest)),
        Some(i) => Ok((parse_sheet_part(&rest[..i], input)?, &rest[i + 1..])),
    }
}

/// lastBang is the index of the last "!" outside single quotes, or -1.
pub(crate) fn last_bang(s: &str) -> Option<usize> {
    let mut last = None;
    let mut in_quote = false;
    for (i, c) in s.bytes().enumerate() {
        match c {
            // An escaped quote closes and opens again: it stays inside the quotes.
            b'\'' => in_quote = !in_quote,
            b'!' if !in_quote => last = Some(i),
            _ => {}
        }
    }
    last
}

/// parseSheetPart parses the part before "!": fully single-quoted, or bare
/// when it holds no blank; a formula needs quotes for more names (Tab1, which
/// reads as a cell), but here only a sheet can stand. It returns the unquoted, unescaped
/// name.
pub(crate) fn parse_sheet_part(
    part: &str,
    input: &str,
) -> std::result::Result<String, gostd::Error> {
    if part.is_empty() {
        return Err(address_err(input, "the sheet name is empty"));
    }
    check_edges(part, input)?;
    if part.starts_with('\'') {
        return unquote_sheet(part, input);
    }
    if part.contains('\'') {
        return Err(address_err(
            input,
            "a sheet name with a quote must be fully quoted",
        ));
    }
    if part.starts_with('[') {
        return Err(address_err(input, "workbook prefixes are not accepted"));
    }
    if part.contains(':') {
        return Err(address_err(input, "3-D spans are not accepted"));
    }
    if part.contains(|c: char| c == '!' || c.is_whitespace()) {
        return Err(address_err(input, "the sheet name must be quoted"));
    }
    Ok(part.into())
}

/// unquoteSheet parses a quoted sheet part (part[0] == '\”) and returns
/// the unquoted, unescaped name.
pub(crate) fn unquote_sheet(part: &str, input: &str) -> std::result::Result<String, gostd::Error> {
    let mut name = String::new();
    let mut rest = &part[1..];
    while let Some(i) = rest.find('\'') {
        name.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        if let Some(after) = rest.strip_prefix('\'') {
            name.push('\'');
            rest = after;
            continue;
        }
        // A lone quote is the closing quote: it must end the part.
        if !rest.is_empty() {
            return Err(address_err(input, "the quoted sheet name is malformed"));
        }
        if name.is_empty() {
            return Err(address_err(input, "the sheet name is empty"));
        }
        check_edges(&name, input)?;
        if name.contains(':') {
            return Err(address_err(input, "3-D spans are not accepted"));
        }
        return Ok(name);
    }
    Err(address_err(input, "the quoted sheet name is not closed"))
}

/// ParseSheet parses the `read --sheet` and `find --sheet` value: only
/// "sheet:" followed by a non-empty name is accepted ("sheet:Q1 Budget";
/// the name is taken as it is, without quoting, since a sheet name
/// cannot hold ":"). A bare "Budget" is refused with a reason that shows
/// the form ("write sheet:Budget"). The error is an *AddressError.
pub fn parse_sheet(s: &str) -> std::result::Result<String, gostd::Error> {
    match s.strip_prefix("sheet:") {
        Some("") => Err(address_err(s, "sheet: needs a sheet name")),
        Some(name) => Ok(name.into()),
        None => Err(address_err(s, "write sheet:Budget for a sheet")),
    }
}

/// SheetID is a sheet's address: "sheet:" and the stored name, unquoted.
pub fn sheet_id(name: &str) -> String {
    format!("sheet:{name}")
}

/// sheet_written is the sheet s names where only a sheet can be: "Budget" or
/// "'Q1 plan'", without sheet:. None for anything else, a sheet: address too.
pub fn sheet_written(s: &str) -> Option<String> {
    let quoted = s.strip_prefix('\'').and_then(|s| s.strip_suffix('\''));
    let name = quoted.map_or_else(|| s.to_string(), |name| name.replace("''", "'"));
    if name.contains([':', '!']) {
        return None;
    }
    parse_ref(&sheet_id(&name)).ok().map(|r| r.sheet)
}

/// quoted_form is address s with the sheet name quoted that its reference
/// needs quoted, None when that does not make it an address.
pub fn quoted_form(s: &str) -> Option<String> {
    let (sheet, rest) = s.rsplit_once('!')?;
    let (kind, sheet) = match sheet.strip_prefix("name:") {
        Some(sheet) => ("name:", sheet),
        None => ("", sheet),
    };
    if sheet.contains('!') {
        return None; // more than one address
    }
    let quoted = format!("{kind}{}!{rest}", xlsx_formula::quote_sheet(sheet));
    (quoted != s && parse_ref(&quoted).is_ok()).then_some(quoted)
}

/// CellKey is the key of a cell in read's `cells` map: the bare A1
/// address ("B2"), without sheet and without "$". Row and col are
/// 1-based and inside the grid.
pub fn cell_key(row: i64, col: i64) -> String {
    let mut b = String::new();
    append_cell_key(&mut b, row, col);
    b
}

/// AppendCellKey appends CellKey(row, col) to b, for the streaming
/// encoder (no allocation per cell).
pub fn append_cell_key(b: &mut String, row: i64, col: i64) {
    append_column_name(b, col);
    let _ = write!(b, "{row}");
}

/// Cell is the sheet-qualified address of one cell, quoted as Excel
/// quotes it: Cell("Q1 Budget", 1, 1) is "'Q1 Budget'!A1".
pub fn cell(sheet: &str, row: i64, col: i64) -> String {
    let mut b = sheet_prefix(sheet, "");
    append_cell_key(&mut b, row, col);
    b
}

/// Area is the sheet-qualified address of the rectangle r1..r2 x c1..c2
/// (1-based, r1 <= r2, c1 <= c2): "Budget!A1:D10", or "Budget!B2" when it
/// is one cell.
pub fn area(sheet: &str, r1: i64, c1: i64, r2: i64, c2: i64) -> String {
    let mut b = cell(sheet, r1, c1);
    if r1 != r2 || c1 != c2 {
        b.push(':');
        append_cell_key(&mut b, r2, c2);
    }
    b
}

/// Rows is the sheet-qualified address of whole rows from..to:
/// "Budget!5:7", and "Budget!5:5" for one row (Excel's form; a bare "5"
/// is not a reference).
pub fn rows(sheet: &str, from: i64, to: i64) -> String {
    format!("{}{from}:{to}", sheet_prefix(sheet, ""))
}

/// Cols is the sheet-qualified address of whole columns from..to
/// (1-based): "Budget!C:E", and "Budget!C:C" for one column.
pub fn cols(sheet: &str, from: i64, to: i64) -> String {
    let mut b = sheet_prefix(sheet, "");
    append_column_name(&mut b, from);
    b.push(':');
    append_column_name(&mut b, to);
    b
}

/// Qualified writes r on sheet in the form ParseRef reads back: the
/// sheet prefix (formula.SheetPrefix) and r without "$" flags. It is the
/// inverse of ParseRef for RefRange: ParseRef(Qualified(s, r)) gives back
/// s and r (normalised).
pub fn qualified(sheet: &str, r: xlsx_formula::Range) -> String {
    let mut r = r;
    (r.from.row_abs, r.from.col_abs) = (false, false);
    (r.to.row_abs, r.to.col_abs) = (false, false);
    sheet_prefix(sheet, "") + &r.string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_formula::{FormulaCell, MAX_COLS, MAX_ROWS, Range};

    fn describe(r: &Ref) -> String {
        let kind = match r.kind {
            REF_SHEET => "sheet",
            REF_RANGE => "range",
            REF_NAME => "name",
            REF_TABLE => "table",
            REF_TABLE_COLUMN => "column",
            _ => "",
        };
        let range = if r.kind == REF_RANGE {
            r.range.string()
        } else {
            String::new()
        };
        format!("{kind}|{}|{range}|{}|{}", r.sheet, r.name, r.column)
    }

    #[test]
    fn refs() {
        for (s, want) in [
            ("Budget!B2", "range|Budget|B2||"),
            ("Budget!A1:D10", "range|Budget|A1:D10||"),
            ("Budget!D10:A1", "range|Budget|A1:D10||"),
            ("Budget!B1:A2", "range|Budget|A1:B2||"),
            ("Budget!5:7", "range|Budget|5:7||"),
            ("Budget!7:5", "range|Budget|5:7||"),
            ("Budget!C:E", "range|Budget|C:E||"),
            ("Budget!c3", "range|Budget|C3||"),
            ("Budget!XFD1048576", "range|Budget|XFD1048576||"),
            ("'Q1 Budget'!A1", "range|Q1 Budget|A1||"),
            ("'Bob''s'!A1", "range|Bob's|A1||"),
            ("''''!A1", "range|'|A1||"),
            ("'Budget'!A1", "range|Budget|A1||"),
            ("'2024'!A1", "range|2024|A1||"),
            ("'A1'!A1", "range|A1|A1||"),
            ("'a!b'!A1", "range|a!b|A1||"),
            ("Ünïcode!A1", "range|Ünïcode|A1||"),
            ("sheet:Budget", "sheet|Budget|||"),
            ("sheet:Q1 Budget", "sheet|Q1 Budget|||"),
            ("name:Tax_Rate", "name|||Tax_Rate|"),
            ("name:Budget!Local", "name|Budget||Local|"),
            ("name:'Q1 Budget'!Local", "name|Q1 Budget||Local|"),
            ("table:Sales", "table|||Sales|"),
            ("table:Sales/column:Amount", "column|||Sales|Amount"),
            ("table:Sales/column:a/column:b", "column|||Sales|a/column:b"),
        ] {
            let r = parse_ref(s).unwrap();
            assert_eq!(describe(&r), want, "parse_ref({s:?})");
            if r.kind == REF_RANGE {
                assert!(
                    !(r.range.from.row_abs
                        || r.range.from.col_abs
                        || r.range.to.row_abs
                        || r.range.to.col_abs),
                    "{s:?} kept $ flags"
                );
                // Round trip: what read prints, parse_ref reads back.
                let back = qualified(&r.sheet, r.range);
                assert_eq!(
                    describe(&parse_ref(&back).unwrap()),
                    want,
                    "round trip of {s:?} via {back:?}"
                );
            }
        }
    }

    #[test]
    fn ref_refusals() {
        for s in [
            "",
            "A1",
            "A1:B2",
            "5:7",
            "!A1",
            "Budget!",
            "Budget!$A$1",
            "Budget!A$1",
            "Budget!$A1:B2",
            "Budget!$5:$7",
            "Budget!R1C1",
            "Budget!R[1]C",
            "Budget!RC",
            "Budget!A1:C",
            "Budget!A:1",
            "Budget!XFE1",
            "Budget!A0",
            "Budget!A1048577",
            "Q1 Budget!A1",
            "'Q1 Budget!A1",
            "Q1 Budget'!A1",
            "'Bob's'!A1",
            "''!A1",
            "[1]Budget!A1",
            "'[1]Budget'!A1x",
            "Jan:Mar!A1",
            "'Jan:Mar'!A1:",
            " Budget!A1",
            "Budget!A1 ",
            "Budget!A1,Budget!B1",
            "Budget!A1 B1",
            "sheet:",
            "name:",
            "name:Budget!",
            "name:!x",
            "name:a!b!c",
            "table:",
            "table:/column:x",
            "table:T/column:",
            "cell:A1",
            "Budget!#REF!",
            "é",
            "'é",
            "é'!",
        ] {
            let err = parse_ref(s).expect_err(s);
            let e = err.downcast_ref::<AddressError>().expect(s);
            assert!(e.input == s && !e.reason.is_empty(), "{s:?}: {err}");
        }
        // $ gets a reason that says what to write.
        assert_eq!(
            parse_ref("Budget!$A$1").unwrap_err().to_string(),
            r#"address "Budget!$A$1": $ is not accepted: write Budget!A1"#
        );
        // A long input is cut in the message.
        assert!(
            parse_ref(&"é".repeat(100))
                .unwrap_err()
                .to_string()
                .starts_with(&format!("address \"{}...\": ", "é".repeat(40)))
        );
    }

    #[test]
    fn sheets() {
        for (s, want) in [
            ("sheet:Budget", "Budget"),
            ("sheet:Q1 Budget", "Q1 Budget"),
            ("sheet:Bob's", "Bob's"),
            ("sheet:A1", "A1"),
        ] {
            assert_eq!(parse_sheet(s).unwrap(), want);
        }
        for s in [
            "Budget",
            "sheet:",
            "",
            "Sheet:Budget",
            "Budget!A1",
            "name:x",
        ] {
            assert!(parse_sheet(s).is_err(), "{s:?} accepted");
        }
        assert!(
            parse_sheet("Budget")
                .unwrap_err()
                .to_string()
                .contains("sheet:Budget")
        );
    }

    #[test]
    fn formatted_addresses() {
        let mut key = String::from("x");
        append_cell_key(&mut key, 10, 27);
        let r = Range {
            from: FormulaCell {
                row: 1,
                col: 1,
                row_abs: true,
                col_abs: true,
            },
            to: FormulaCell {
                row: 2,
                col: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        for (got, want) in [
            (sheet_id("Q1 Budget"), "sheet:Q1 Budget"),
            (cell_key(2, 2), "B2"),
            (cell_key(MAX_ROWS, MAX_COLS), "XFD1048576"),
            (key, "xAA10"),
            (cell("Budget", 1, 1), "Budget!A1"),
            (cell("Q1 Budget", 1, 1), "'Q1 Budget'!A1"),
            (cell("Bob's", 3, 2), "'Bob''s'!B3"),
            (cell("2024", 1, 1), "'2024'!A1"),
            (cell("A1", 1, 1), "'A1'!A1"),
            (cell("R1C1", 1, 1), "'R1C1'!A1"),
            (area("Budget", 1, 1, 10, 4), "Budget!A1:D10"),
            (area("Budget", 2, 2, 2, 2), "Budget!B2"),
            (rows("Budget", 5, 7), "Budget!5:7"),
            (rows("Budget", 5, 5), "Budget!5:5"),
            (cols("Budget", 3, 5), "Budget!C:E"),
            (cols("Q1 Budget", 3, 3), "'Q1 Budget'!C:C"),
            (qualified("Budget", r), "Budget!A1:B2"),
        ] {
            assert_eq!(got, want);
        }
    }
}
