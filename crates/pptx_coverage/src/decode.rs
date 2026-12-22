//! Reading the generated files back: `json.Unmarshal` into the structs of
//! this crate, with its messages.
use gostd::{Result, errorf, json};
use std::collections::BTreeMap;

/// A type `json.Unmarshal` can fill. A null leaves a scalar or a struct as
/// it is and empties a list, a map or a pointer.
pub(crate) trait FromJson: Default {
    /// The Go type, as messages name it.
    fn go_type() -> String;
    /// Reads the value b, found at the place at.
    fn from_json(&mut self, b: &[u8], at: &At<'_>) -> Result<()>;
}

/// The place of a value: the type decoded into, or a member of a place.
pub(crate) enum At<'a> {
    /// The value itself: the name of its struct.
    Root(&'a str),
    /// The value of a struct's field.
    Field(&'a At<'a>, &'a str),
    /// The value of a map's key.
    Key(&'a At<'a>, &'a str),
    /// An element of a list.
    Index(&'a At<'a>, usize),
}

impl At<'_> {
    /// The path from the root, as messages write it.
    fn path(&self) -> String {
        match self {
            At::Root(name) => name.to_string(),
            At::Field(p, k) | At::Key(p, k) => format!("{}.{k}", p.path()),
            At::Index(p, i) => format!("{}.{i}", p.path()),
        }
    }
}

/// Fills v from the JSON text b.
pub(crate) fn unmarshal<T: FromJson>(b: &[u8], v: &mut T) -> Result<()> {
    json::compact(b)?; // a syntax error comes before any other
    let typ = T::go_type();
    let b = gostd::strings::bytes::trim_space(b);
    // The name of a struct type; one without a name has none.
    let name = typ.split_once('.').map_or("", |(_, name)| name);
    v.from_json(b, &At::Root(name))
}

/// The error for the value b, whose kind (or, with number, whose text) the
/// Go type typ cannot hold.
fn mismatch(b: &[u8], number: bool, at: &At<'_>, typ: &str) -> gostd::Error {
    let kind = match b.first() {
        Some(b'{') => "object".to_string(),
        Some(b'[') => "array".to_string(),
        Some(b'"') => "string".to_string(),
        Some(b't' | b'f') => "bool".to_string(),
        _ if number => format!("number {}", String::from_utf8_lossy(b)),
        _ => "number".to_string(),
    };
    let place = match at {
        At::Root(_) => "Go value".to_string(),
        At::Field(..) | At::Key(..) => format!("Go struct field {}", at.path()),
        At::Index(..) => at.path(),
    };
    errorf!("json: cannot unmarshal {kind} into {place} of type {typ}")
}

impl FromJson for String {
    fn go_type() -> String {
        "string".into()
    }
    fn from_json(&mut self, b: &[u8], at: &At<'_>) -> Result<()> {
        match b.first() {
            Some(b'"') => *self = json::parse_string(b)?,
            Some(b'n') => {}
            _ => return Err(mismatch(b, false, at, &Self::go_type())),
        }
        Ok(())
    }
}

impl FromJson for bool {
    fn go_type() -> String {
        "bool".into()
    }
    fn from_json(&mut self, b: &[u8], at: &At<'_>) -> Result<()> {
        match b.first() {
            Some(b't') => *self = true,
            Some(b'f') => *self = false,
            Some(b'n') => {}
            _ => return Err(mismatch(b, false, at, &Self::go_type())),
        }
        Ok(())
    }
}

/// The numbers of the maps are Go's int64, those of the structs int.
impl FromJson for i64 {
    fn go_type() -> String {
        "int64".into()
    }
    fn from_json(&mut self, b: &[u8], at: &At<'_>) -> Result<()> {
        if b.first() == Some(&b'n') {
            return Ok(());
        }
        match std::str::from_utf8(b).ok().and_then(|s| s.parse().ok()) {
            Some(n) => *self = n,
            None if matches!(at, At::Field(..)) => return Err(mismatch(b, true, at, "int")),
            None => return Err(mismatch(b, true, at, "int64")),
        }
        Ok(())
    }
}

impl<T: FromJson> FromJson for Option<T> {
    fn go_type() -> String {
        T::go_type()
    }
    fn from_json(&mut self, b: &[u8], at: &At<'_>) -> Result<()> {
        if b.first() == Some(&b'n') {
            *self = None;
            return Ok(());
        }
        self.get_or_insert_default().from_json(b, at)
    }
}

impl<T: FromJson> FromJson for Vec<T> {
    fn go_type() -> String {
        format!("[]{}", T::go_type())
    }
    fn from_json(&mut self, b: &[u8], at: &At<'_>) -> Result<()> {
        if !matches!(b.first(), Some(b'[' | b'n')) {
            return Err(mismatch(b, false, at, &Self::go_type()));
        }
        // As in Go, a repeated list is read over the elements it has.
        let elems = json::raw_array(b)?;
        self.resize_with(elems.len(), T::default);
        for (i, (v, e)) in self.iter_mut().zip(&elems).enumerate() {
            v.from_json(e, &At::Index(at, i))?;
        }
        Ok(())
    }
}

impl<T: FromJson> FromJson for BTreeMap<String, T> {
    fn go_type() -> String {
        format!("map[string]{}", T::go_type())
    }
    fn from_json(&mut self, b: &[u8], at: &At<'_>) -> Result<()> {
        match b.first() {
            Some(b'{') => {}
            Some(b'n') => {
                self.clear();
                return Ok(());
            }
            _ => return Err(mismatch(b, false, at, &Self::go_type())),
        }
        for (k, e) in json::raw_members(b)? {
            let mut v = T::default();
            v.from_json(&e, &At::Key(at, &k))?;
            self.insert(k, v);
        }
        Ok(())
    }
}

/// The members of the object b for a struct of type T; null has none.
pub(crate) fn members<T: FromJson>(
    b: &[u8],
    at: &At<'_>,
) -> Result<Vec<(String, json::RawMessage)>> {
    match b.first() {
        Some(b'{' | b'n') => json::raw_members(b),
        _ => Err(mismatch(b, false, at, &T::go_type())),
    }
}

/// Implements `FromJson` for a struct from its Go type and its members. A
/// name matches exactly, else without regard to case, as in Go.
macro_rules! from_json {
    ($t:ty, $go:literal, { $($key:literal => $field:ident),* $(,)? }) => {
        impl $crate::decode::FromJson for $t {
            fn go_type() -> String {
                $go.into()
            }
            fn from_json(&mut self, b: &[u8], at: &$crate::decode::At<'_>) -> gostd::Result<()> {
                use $crate::decode::{At, members};
                const KEYS: &[&str] = &[$($key),*];
                for (k, e) in members::<Self>(b, at)? {
                    let key = KEYS.iter().find(|x| **x == k).or_else(|| KEYS.iter().find(|x| gostd::strings::equal_fold(x, &k)));
                    match key.copied() {
                        $(Some($key) => self.$field.from_json(&e, &At::Field(at, &k))?,)*
                        _ => {}
                    }
                }
                Ok(())
            }
        }
    };
}
pub(crate) use from_json;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Counts, Universe};

    fn message<T: FromJson>(b: &str) -> String {
        unmarshal(b.as_bytes(), &mut T::default())
            .unwrap_err()
            .to_string()
    }

    /// The messages are Go 1.27's.
    #[test]
    fn messages() {
        for (b, want) in [
            ("[]", "array into Go value of type coverage.Universe"),
            (
                r#"{"schema":1}"#,
                "number into Go struct field Universe.schema of type string",
            ),
            (
                r#"{"enums":[]}"#,
                "array into Go struct field Universe.enums of type map[string][]string",
            ),
            (
                r#"{"enums":{"a":[1]}}"#,
                "number into Universe.enums.a.0 of type string",
            ),
            (
                r#"{"items":{}}"#,
                "object into Go struct field Universe.items of type []coverage.Item",
            ),
            (
                r#"{"items":[1]}"#,
                "number into Universe.items.0 of type coverage.Item",
            ),
            (
                r#"{"items":[{"min":"x"}]}"#,
                "string into Go struct field Universe.items.0.min of type int",
            ),
            (
                r#"{"items":[{"min":1.5}]}"#,
                "number 1.5 into Go struct field Universe.items.0.min of type int",
            ),
            (
                r#"{"ITEMS":[{"MIN":true}]}"#,
                "bool into Go struct field Universe.ITEMS.0.MIN of type int",
            ),
            (
                r#"{"items":[{"default":1}]}"#,
                "number into Go struct field Universe.items.0.default of type string",
            ),
        ] {
            assert_eq!(
                message::<Universe>(b),
                format!("json: cannot unmarshal {want}"),
                "{b}"
            );
        }
        let b = r#"{"values":{"a":{"b":1.5}}}"#;
        assert_eq!(
            message::<Counts>(b),
            "json: cannot unmarshal number 1.5 into Go struct field Counts.values.a.b of type int64"
        );
        assert_eq!(message::<Universe>(""), "unexpected end of JSON input");
        assert_eq!(
            message::<Universe>("{} x"),
            "invalid character 'x' after top-level value"
        );
    }

    #[test]
    fn repeated_members() {
        let mut u = Universe::default();
        unmarshal(
            br#"{"items":[{"min":1}],"items":[{"path":"q"}],"schema":null}"#,
            &mut u,
        )
        .unwrap();
        assert_eq!(
            (u.items[0].path.as_str(), u.items[0].min, u.items.len()),
            ("q", 1, 1)
        );
        let mut c = Counts::default();
        unmarshal(
            br#" {"values":{"a":{"b":1}},"values":{"a":{"c":2}}} "#,
            &mut c,
        )
        .unwrap();
        assert_eq!(c.values["a"], BTreeMap::from([("c".to_string(), 2)]));
    }
}
