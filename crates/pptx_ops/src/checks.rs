use gostd::strconv::{format_float, itoa};
use gostd::{Error, Result, bail, errorf};
use pptx_derive::format_num;
use pptx_ops_prop::Units;

/// stored returns the value of simple type typ that s names, in either
/// spelling (round_rect or roundRect), as the file stores it. Any other
/// text is returned as it is: a file may store a value its type does not
/// have, and read shows that one as stored.
pub(crate) fn stored(typ: &str, s: &str) -> String {
    let names = ooxml_schema::enum_(typ);
    cli::token(s, names).unwrap_or(s).to_string()
}

/// named returns the stored value that s names in names, (shown, stored)
/// pairs whose shown name is the tool's own. Text that is no name is
/// returned as it is, as stored does, but the stored spelling of one that
/// has a name is refused: no value is shown so.
pub(crate) fn named(names: &[(&str, &str)], s: &str) -> Result<String> {
    if let Some((_, v)) = names.iter().find(|(shown, _)| *shown == s) {
        return Ok(v.to_string());
    }
    if names.iter().any(|(_, v)| *v == s) {
        bail!("{}", not_named(names, s));
    }
    Ok(s.to_string())
}

/// not_named says that s is none of names, and which there are.
fn not_named(names: &[(&str, &str)], s: &str) -> String {
    let shown: Vec<&str> = names.iter().map(|(shown, _)| *shown).collect();
    cli::not_a_token(s, &shown)
}

/// check_named checks that s is one of names; path is the field's in the
/// operation, which the message starts with.
pub(crate) fn check_named(names: &[(&str, &str)], s: &str, path: &str) -> Result<()> {
    let v = named(names, s).map_err(|e| errorf!("{path}: {e}"))?;
    if names.iter().any(|(_, stored)| *stored == v) {
        return Ok(());
    }
    let e = pptx_ops_edit::err_schema();
    bail!(wrap e; "{path}: {}", not_named(names, s));
}

/// check_token checks that s names a value of simple type typ, for the
/// field at path.
pub(crate) fn check_token(typ: &str, s: &str, path: &str) -> Result<()> {
    let names = ooxml_schema::enum_(typ);
    if cli::token(s, names).is_some() {
        return Ok(());
    }
    let e = pptx_ops_edit::err_schema();
    bail!(wrap e; "{path}: {}", cli::not_a_token(s, names));
}

/// check_number checks v, a value as it is stored, against the type of
/// attribute attr of ctype, for the field at path, which shows it so.
pub(crate) fn check_number(ctype: &str, attr: &str, v: &str, path: &str) -> Result<()> {
    let Err(err) = pptx_ops_edit::check_attr(ctype, attr, v) else {
        return Ok(());
    };
    match bounds(ctype, attr) {
        Some([min, max]) => {
            bail!(wrap err; "{path}: {v} is not a whole number from {min} to {max}")
        }
        None => bail!(wrap err; "{path}: {v} is not a value it can have"),
    }
}

/// bounds returns the least and the greatest whole number attribute attr of
/// ctype holds, None for an attribute that holds no whole number.
fn bounds(ctype: &str, attr: &str) -> Option<[i64; 2]> {
    let typ = pptx_ops_edit::attr_type(ctype, attr)?;
    type_bounds(&typ)
}

/// type_bounds is bounds of a simple type: of the first member of a union
/// that has some.
fn type_bounds(typ: &str) -> Option<[i64; 2]> {
    if let Some(range) = ooxml_schema::int_range(typ) {
        return Some(range);
    }
    let st = ooxml_schema::simple_type(typ)?;
    let mut members = st.union.iter();
    if let Some(range) = members.find_map(|m| type_bounds(m)) {
        return Some(range);
    }
    let base = type_bounds(st.base);
    let [low, high] = base.unwrap_or([i64::MIN, i64::MAX]);
    if base.is_none() && !(st.has_min && st.has_max) {
        return None;
    }
    Some([
        if st.has_min { st.min } else { low },
        if st.has_max { st.max } else { high },
    ])
}

/// checkLength checks a length in the plan's units, rounded to whole EMU as
/// it would be stored, against the type of attr, for the field at path.
pub(crate) fn check_length(ctype: &str, attr: &str, u: &Units, v: f64, path: &str) -> Result<()> {
    let Err(err) = check_emu(ctype, attr, u.to_emu(v)) else {
        return Ok(());
    };
    let shown = format_num(v);
    let Some([min, max]) = bounds(ctype, attr) else {
        bail!(wrap err; "{path}: {shown} is out of range");
    };
    let (min, max) = (u.length(min as f64), u.length(max as f64));
    bail!(wrap err; "{path}: {shown} is not from {min} to {max}")
}

/// checkEMU checks a length in EMU, rounded to whole EMU as it would be
/// stored, against the schema type of attr, refusing before conversion a
/// value too large for an int64 (which would wrap).
pub(crate) fn check_emu(ctype: &str, attr: &str, x: f64) -> Result<()> {
    if x > (i64::MAX / 2) as f64 || x < (i64::MIN / 2) as f64 {
        let e = pptx_ops_edit::err_schema();
        bail!(wrap e; "{} EMU is out of range", format_float(x, 'g', -1, 64));
    }
    pptx_ops_edit::check_attr(ctype, attr, &itoa(pptx_derive::round_emu(x).0))
}

/// lead_path returns the path of the field a fault's message starts with
/// ("line.color: ...", "box: ..."), "" when it starts with none of an
/// operation's fields, of which known tells the names.
pub(crate) fn lead_path<'a>(msg: &'a str, known: &dyn Fn(&str) -> bool) -> &'a str {
    let part = |c: char| c == '_' || c.is_ascii_lowercase() || c.is_ascii_digit();
    let name = msg.find(|c| !part(c)).unwrap_or(msg.len());
    if !known(&msg[..name]) {
        return "";
    }
    let whole = msg
        .find(|c: char| !(c == '_' || c.is_ascii_alphanumeric() || matches!(c, '.' | '[' | ']')))
        .unwrap_or(msg.len());
    if msg[whole..].starts_with(": ") {
        &msg[..whole]
    } else {
        &msg[..name]
    }
}

/// is_kept reports whether err is a fault of a value a file may already
/// store: one its type does not have.
pub(crate) fn is_kept(err: &Error) -> bool {
    err.is(&pptx_ops_edit::err_schema()) || err.is(&pptx_ops_edit::err_placeholder_color())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A length out of range is said in the plan's units.
    #[test]
    fn says_ranges_in_the_plans_units() {
        for (u, v, want) in [
            ("pt", 1600.0, "line.width: 1600 is not from 0 to 1584"),
            ("emu", -1.0, "line.width: -1 is not from 0 to 20116800"),
        ] {
            let err = check_length(
                "a:CT_LineProperties",
                "w",
                &Units(u.into()),
                v,
                "line.width",
            );
            assert_eq!(err.unwrap_err().to_string(), want);
        }
        let err = check_number("a:CT_Connection", "idx", "-1", "from_glue").unwrap_err();
        assert_eq!(
            err.to_string(),
            "from_glue: -1 is not a whole number from 0 to 4294967295"
        );
    }

    #[test]
    fn finds_the_path_a_message_starts_with() {
        let known = |n: &str| n == "line" || n == "box";
        for (msg, want) in [
            ("line.color: no", "line.color"),
            ("line.color.mods[1].tint: no", "line.color.mods[1].tint"),
            ("box: no", "box"),
            ("box x: no", "box"),
            ("line. No", "line"),
            ("other: no", ""),
        ] {
            assert_eq!(lead_path(msg, &known), want, "{msg}");
        }
    }
}
