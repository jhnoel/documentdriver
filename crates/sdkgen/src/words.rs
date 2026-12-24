//! The type words of `help <op>`, read once for every language: each
//! package's generator only says how it writes a [`Word`].
use crate::*;
use cli::FieldDoc;

/// What a type word says a field holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    /// Text.
    Str,
    /// One of these strings.
    Names(Vec<String>),
    /// true or false.
    Bool,
    /// A whole number.
    Int,
    /// A number.
    Num,
    /// Any JSON value.
    Json,
    /// A list of these.
    List(Box<Word>),
    /// An object of these by names of its own.
    Map(Box<Word>),
    /// The object whose fields the reference lists.
    Object,
    /// Any of these.
    Any(Vec<Word>),
}

/// Reads the type of field f. The table is closed: a word it does not hold
/// is an error.
pub fn word(f: &FieldDoc) -> Result<Word> {
    let mut w = parse(&f.type_).ok_or_else(|| {
        format!(
            "the type word {:?} is not in the table of docs/python-sdk-design.md and docs/js-sdk-design.md, section 4",
            f.type_
        )
    })?;
    if !f.enum_.is_empty() && !named(&mut w, &f.enum_) {
        return Err(format!("allowed values on the type {:?}", f.type_));
    }
    Ok(w)
}

/// Puts the allowed values where w holds text, or a list of them.
fn named(w: &mut Word, values: &[String]) -> bool {
    match w {
        Word::Str | Word::Names(_) => {
            *w = Word::Names(values.to_vec());
            true
        }
        Word::List(item) => named(item, values),
        _ => false,
    }
}

/// Splits s at " or " outside parentheses.
fn alternatives(s: &str) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0, 0, Vec::new());
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ' ' if depth == 0 && i >= from && s[i..].starts_with(" or ") => {
                out.push(&s[from..i]);
                from = i + " or ".len();
            }
            _ => {}
        }
    }
    out.push(&s[from..]);
    out
}

/// Reads one type word, None for one that is not in the table.
fn parse(s: &str) -> Option<Word> {
    let s = match s {
        "html, or a list of html" => "string or list of string",
        "rows of values" => "list of list of value",
        r#"object|"none""# => r#""none" or object"#,
        "workbook|sheet:Name" => "string",
        _ => s,
    };
    let all = alternatives(s);
    if all.len() > 1 {
        let mut any: Vec<Word> = Vec::new();
        for word in all {
            let parts = match parse(word)? {
                Word::Any(parts) => parts,
                part => vec![part],
            };
            for part in parts {
                if !any.contains(&part) {
                    any.push(part);
                }
            }
        }
        return Some(Word::Any(any));
    }
    if let Some(inner) = s.strip_prefix('(') {
        return parse(inner.strip_suffix(')')?);
    }
    if let Some(item) = s.strip_prefix("list of ") {
        let item = counted(item).unwrap_or(item);
        return Some(Word::List(Box::new(parse(item).or_else(|| one(item))?)));
    }
    if let Some(item) = s.strip_prefix("object of ") {
        return Some(Word::Map(Box::new(parse(item).or_else(|| one(item))?)));
    }
    Some(match s {
        "string" | "address" => Word::Str,
        "boolean" => Word::Bool,
        "integer" => Word::Int,
        "number" | "points" | "point" => Word::Num,
        "length" => Word::Any(vec![Word::Num, Word::Str]),
        "value" => Word::Json,
        "object" => Word::Object,
        r#""none""# => Word::Names(vec!["none".into()]),
        _ => return names(s),
    })
}

/// Reads a word in the plural: numbers, addresses.
fn one(s: &str) -> Option<Word> {
    ["es", "s"]
        .into_iter()
        .find_map(|end| s.strip_suffix(end).and_then(parse))
}

/// Reads a list of the values a field allows (before|after).
fn names(s: &str) -> Option<Word> {
    const TYPES: [&str; 10] = [
        "length", "string", "address", "boolean", "integer", "number", "points", "value", "object",
        "html",
    ];
    let value = |n: &str| {
        !n.is_empty()
            && n.bytes().all(|c| c == b'_' || c.is_ascii_lowercase())
            && !TYPES.contains(&n)
    };
    let all: Vec<&str> = s.split('|').collect();
    (all.len() > 1 && all.iter().all(|n| value(n)))
        .then(|| Word::Names(all.into_iter().map(String::from).collect()))
}

/// What a counted list holds: `2 numbers` is `numbers`.
fn counted(item: &str) -> Option<&str> {
    let (n, rest) = item.split_once(' ')?;
    (!n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) && !rest.is_empty()).then_some(rest)
}

/// What stands between the path of f and a key of the object it holds.
pub fn separator(f: &FieldDoc) -> &'static str {
    cli::object_separator(&f.type_).unwrap_or(".")
}

/// Returns fields with prefix cut from their paths, at every depth.
pub fn trim_paths(fields: &[FieldDoc], prefix: &str) -> Vec<FieldDoc> {
    let cut = |f: &FieldDoc| FieldDoc {
        name: f.name.strip_prefix(prefix).unwrap_or(&f.name).to_string(),
        fields: trim_paths(&f.fields, prefix),
        ..f.clone()
    };
    fields.iter().map(cut).collect()
}

/// The fields of the object f holds, named from the object.
pub fn held(f: &FieldDoc) -> Vec<FieldDoc> {
    trim_paths(&f.fields, &format!("{}{}", f.name, separator(f)))
}

/// The kinds of object one module has defined: a kind several fields hold
/// is defined once.
#[derive(Default)]
pub struct Kinds(std::collections::HashMap<&'static str, String>);

impl Kinds {
    /// Reports whether the kind of f's object is defined already; a second
    /// object of the same name with other fields is an error.
    pub fn known(&mut self, f: &FieldDoc) -> Result<bool> {
        let facts = format!("{:?} {:?}", held(f), f.forms);
        match self.0.get(f.object) {
            Some(old) if *old == facts => Ok(true),
            Some(_) => Err(format!("two kinds of object are named {}", f.object)),
            None => {
                self.0.insert(f.object, facts);
                Ok(false)
            }
        }
    }
}

/// The fields of one form of an object: those the form needs, required, and
/// those it may have.
pub fn form_fields(fields: &[FieldDoc], (needs, may): &cli::Form) -> Result<Vec<FieldDoc>> {
    let find = |n: &&str, required: bool| {
        let f = fields
            .iter()
            .find(|f| f.name == **n)
            .ok_or_else(|| format!("a form names {n}, which is no field"))?;
        Ok(FieldDoc {
            required,
            ..f.clone()
        })
    };
    let needs = needs.iter().map(|n| find(n, true));
    needs.chain(may.iter().map(|n| find(n, false))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a type word as Debug writes it, or "error".
    fn read(typ: &str, values: &[&str]) -> String {
        let f = FieldDoc {
            type_: typ.into(),
            enum_: values.iter().map(|v| v.to_string()).collect(),
            ..Default::default()
        };
        word(&f).map_or("error".into(), |w| format!("{w:?}"))
    }

    #[test]
    fn reads_type_words() {
        for (typ, want) in [
            ("address or list of addresses", "Any([Str, List(Str)])"),
            ("html, or a list of html", "Any([Str, List(Str)])"),
            ("rows of values", "List(List(Json))"),
            ("list of list of 3 values", "List(List(Json))"),
            ("list of 4 numbers or object", "Any([List(Num), Object])"),
            (
                "list of (string or object of numbers)",
                "List(Any([Str, Map(Num)]))",
            ),
            ("object of (number or string)", "Map(Any([Num, Str]))"),
            (r#"object|"none""#, r#"Any([Names(["none"]), Object])"#),
            ("up|down or integer", r#"Any([Names(["up", "down"]), Int])"#),
            ("length or string", "Any([Num, Str])"),
            ("list of 2 lengths", "List(Any([Num, Str]))"),
            ("strin", "error"),
            ("list of", "error"),
            ("object|html", "error"),
        ] {
            assert_eq!(read(typ, &[]), want, "{typ}");
        }
        assert_eq!(read("list of string", &["a"]), r#"List(Names(["a"]))"#);
        assert_eq!(read("number", &["a"]), "error");
    }
}
