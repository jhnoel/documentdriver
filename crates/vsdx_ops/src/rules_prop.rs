use crate::*;
use gostd::json;

/// checkPropRules reports the first shape data rule s breaks: a
/// prop.add name that is not [A-Za-z_][A-Za-z0-9_]*, or a date value
/// whose string is not YYYY-MM-DDThh:mm:ss. It returns false for a
/// spec it does not apply to. Chunk CC8.
pub(crate) fn check_prop_rules(s: &dyn Spec) -> Option<(String, String)> {
    let bad_date =
        |v: &json::Value| prop_date_string(v).is_some_and(|ds| !valid_prop_date_text(ds));
    if let Some(v) = spec_as::<PropAddSpec>(s) {
        if !v.name.is_empty() && !cli::valid_identifier(&v.name) {
            return broken(
                "name must be ASCII letters, digits and _, not starting with a digit",
                "name",
            );
        }
        if v.type_ == "date" && bad_date(&v.value) {
            return broken("date value must be YYYY-MM-DDThh:mm:ss", "value");
        }
    } else if let Some(v) = spec_as::<PropSetSpec>(s)
        && bad_date(&v.value)
    {
        return broken("date value must be YYYY-MM-DDThh:mm:ss", "value");
    }
    None
}

/// propDateString returns the date string of a plan date value
/// ({"date": "..."} as read shows it) and whether the value is one.
/// A date value whose string is not a string comes back empty with
/// true, so the caller refuses it. Chunk CC8.
pub(crate) fn prop_date_string(value: &json::Value) -> Option<&str> {
    let json::Value::Object(m) = value else {
        return None;
    };
    Some(match m.get("date")? {
        json::Value::String(s) => s,
        _ => "",
    })
}

/// validPropDateText reports whether s is YYYY-MM-DDThh:mm:ss with a
/// valid calendar value and nothing else (no zone, no fraction).
/// Chunk CC8.
pub(crate) fn valid_prop_date_text(s: &str) -> bool {
    s.len() == 19 && gostd::time::parse("2006-01-02T15:04:05", s).is_ok()
}
