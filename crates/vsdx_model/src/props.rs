use crate::*;
use gostd::fmt::q;
use gostd::json::Value;
use vsdx_inherit::{Origin, Resolver, Shape};
use vsdx_sheet::Key;

/// propTypes is the Property Type code table: the Type cell holds one of
/// these codes and the Value cell renders by it. Provenance: shape data
/// type codes from the format researcher's notes section 8 (UNCONFIRMED,
/// VE9); the corpus evidence of 2026-11-17 agrees, with type 5 rows
/// storing U DATE and ISO text, type 2 numbers where a length U such as
/// MM rides beside the value in inches, types 0, 1 and 4 storing STR,
/// type 7 currency and types 3 and 6 never occurring in the corpus.
pub(crate) const PROP_TYPES: [&str; 8] = [
    "string",
    "fixed_list",
    "number",
    "boolean",
    "variable_list",
    "date",
    "duration",
    "currency",
];

/// readProps returns the shape's effective shape data rows (Property
/// section) in order: label, type from the Type cell, value from the
/// Value cell by type, format, hidden (Invisible) and linked
/// (DataLinked). A row whose value does not parse as its type keeps the
/// stored text as a string and gets an omission. Chunk M3.
pub(crate) fn read_props(shape: &str, r: &Resolver, s: &Shape) -> (Vec<Prop>, Vec<Omission>) {
    let mut props = Vec::new();
    let mut omitted = Vec::new();
    for row in r.rows(Some(s), vsdx_vsd::SECTION_PROPERTY) {
        let id = vsdx_vsd::prop_id(shape, &row.key.row);
        let mut leave_out = |reason: String| omitted.push(prop_omission(&id, &reason));
        let label = prop_row_label(r, s, &row);
        let (code, bad_type) = prop_row_type(r, s, &row.key);
        if let Some(raw) = bad_type {
            leave_out(format!("type {} is not a known property type", q(&raw)));
        }
        let v = prop_row_value(r, s, &row.key, code);
        if let Some(reason) = v.omitted {
            leave_out(reason);
        }
        let format = prop_row_text(r, s, &row.key, "Format");
        let mut flag = |cell: &'static str| {
            prop_row_bool(r, s, &row.key, cell).unwrap_or_else(|raw| {
                leave_out(format!("{cell} value {} is not a boolean", q(&raw)));
                false
            })
        };
        let hidden = flag("Invisible");
        let linked = flag("DataLinked");
        props.push(Prop {
            id,
            label,
            type_: PROP_TYPES[code].into(),
            value: v.value,
            format,
            unit: v.unit,
            hidden,
            linked,
            origin: v.origin.filter(|o| !o.is_empty()).unwrap_or(row.origin),
        });
    }
    (props, omitted)
}

/// propRowLabel returns the row's Label cell, or the row name when no
/// sheet on the chain stores a Label. Chunk M3.
pub(crate) fn prop_row_label(r: &Resolver, s: &Shape, row: &vsdx_inherit::Row) -> String {
    match r.cell(Some(s), &row.key.with_cell("Label")) {
        Some((c, _)) => c.v.into_owned(),
        None => row.key.row.clone().into_owned(),
    }
}

/// propRowType returns the row's type name and code from its Type cell.
/// An absent Type is the first code (string); a Type that does not parse
/// as a code in the table comes back as string with bad set and raw
/// holding the stored text for an omission. Chunk M3.
pub(crate) fn prop_row_type(r: &Resolver, s: &Shape, key: &Key) -> (usize, Option<String>) {
    let Some((c, _)) = r.cell(Some(s), &key.with_cell("Type")) else {
        return (0, None);
    };
    match vsdx_vsd::number(&c.v).and_then(|f| (0..PROP_TYPES.len()).find(|n| *n as f64 == f)) {
        Some(n) => (n, None),
        None => (0, Some(c.v.into_owned())),
    }
}

/// PropValue is what a row's Value cell gives: the value, its unit, the
/// cell's origin (None when no sheet stores it) and why the value is not
/// of the row's type.
#[derive(Default)]
pub(crate) struct PropValue {
    pub(crate) value: Value,
    pub(crate) unit: String,
    pub(crate) origin: Option<Origin>,
    pub(crate) omitted: Option<String>,
}

/// propRowValue returns the row's Value by its type code: a number for
/// number and currency, a boolean for boolean, map{"date": ...} for
/// date and the stored text for everything else. The unit is the Value
/// cell's U only for a number with a length unit; the value stays in
/// stored inches. A value that does not parse as its type comes back as
/// the stored text with an omission, except a date, which comes back
/// with no value (nil) and an omission (chunk CC8). Chunk M3.
pub(crate) fn prop_row_value(r: &Resolver, s: &Shape, key: &Key, code: usize) -> PropValue {
    let (text, cell_unit, origin) = match r.cell(Some(s), &key.with_cell("Value")) {
        Some((c, origin)) => (c.v, c.u, Some(origin)),
        None => Default::default(),
    };
    let mut out = PropValue {
        origin,
        ..PropValue::default()
    };
    match code {
        // number, currency
        2 | 7 => {
            if code == 2 {
                out.unit = cell_unit.into_owned();
            }
            if let Some(f) = vsdx_vsd::number(&text) {
                out.value = Value::Float(f);
                return out;
            }
            out.omitted = Some(format!("value {} is not a number", q(&text)));
        }
        // boolean
        3 => {
            if let Some(b) = vsdx_vsd::bool(&text) {
                out.value = Value::Bool(b);
                return out;
            }
            out.omitted = Some(format!("value {} is not a boolean", q(&text)));
        }
        // date
        5 => {
            if valid_prop_date(&text) {
                out.value =
                    Value::Object([("date".to_string(), Value::String(text.into_owned()))].into());
            } else {
                out.omitted = Some(format!("date value {} is not a date", q(&text)));
            }
            return out;
        }
        // string, fixed_list, variable_list, duration: the stored text.
        _ => {}
    }
    out.value = Value::String(text.into_owned());
    out
}

/// propRowText returns the effective V of a Property cell (Format), or
/// "" when no sheet on the chain stores it. Chunk M3.
pub(crate) fn prop_row_text(r: &Resolver, s: &Shape, key: &Key, cell: &'static str) -> String {
    r.cell(Some(s), &key.with_cell(cell))
        .map(|(c, _)| c.v)
        .unwrap_or_default()
        .into_owned()
}

/// propRowBool returns the effective boolean of a Property cell
/// (Invisible, DataLinked): absent is false; a stored value that does
/// not parse comes back false with bad set and raw holding the stored
/// text for an omission. Chunk M3.
pub(crate) fn prop_row_bool(
    r: &Resolver,
    s: &Shape,
    key: &Key,
    cell: &'static str,
) -> Result<bool, String> {
    match r.cell(Some(s), &key.with_cell(cell)) {
        None => Ok(false),
        Some((c, _)) => vsdx_vsd::bool(&c.v).ok_or(c.v.into_owned()),
    }
}

/// validPropDate reports whether s is a stored date in read's form,
/// YYYY-MM-DDThh:mm:ss with a valid calendar value and nothing else
/// (no zone, no fraction). Chunk CC8.
pub(crate) fn valid_prop_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 19
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
    {
        return false;
    }
    if (0..b.len()).any(|i| !matches!(i, 4 | 7 | 10 | 13 | 16) && !b[i].is_ascii_digit()) {
        return false;
    }
    gostd::time::parse("2006-01-02T15:04:05", s).is_ok()
}

/// propOmission returns one value that could not be derived faithfully,
/// naming the prop by its ID. Chunk M3.
pub(crate) fn prop_omission(id: &str, reason: &str) -> Omission {
    Omission {
        prop: id.into(),
        reason: reason.into(),
    }
}
