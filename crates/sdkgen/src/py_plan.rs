//! Each format's plan builder, <format>/plan.py: one method per operation,
//! one TypedDict per object a field holds.
use crate::pytext::{class, doc, ident, literal, quote, title};
use crate::tables::Format;
use crate::words::{Kinds, Word, form_fields, held, separator, word};
use crate::*;
use cli::FieldDoc;
use std::collections::{HashMap, HashSet};

/// The public names of the base class Plan, which no operation may give.
const RESERVED: [&str; 6] = ["add", "ops", "base", "format", "to_dict", "to_json"];
/// The names of typing a module may import, in import order.
const TYPING: [&str; 8] = [
    "List",
    "Literal",
    "Mapping",
    "Optional",
    "Sequence",
    "Tuple",
    "TypedDict",
    "Union",
];
/// The width lines are broken at.
const LINE: usize = 100;

/// What the types of one module need: the typing names to import and the
/// TypedDicts, in the order they are defined.
struct Generator {
    used: HashSet<&'static str>,
    classes: Vec<String>,
    defined: HashMap<String, String>,
    dicts: Vec<String>,
    kinds: Kinds,
}

/// Returns the text of a format's plan.py.
pub fn module(f: &Format) -> Result<String> {
    let own = ["Plan", "Json"]
        .into_iter()
        .chain(TYPING)
        .map(|n| (n.to_string(), format!("the module's own {n}")))
        .collect();
    let mut g = Generator {
        used: HashSet::new(),
        classes: Vec::new(),
        defined: own,
        dicts: Vec::new(),
        kinds: Kinds::default(),
    };
    let plan = g.plan_class(f)?;
    let mut b = py_module::MARKER.to_string();
    b += &format!(
        "\"\"\"The {} plan builder: one method per operation, and the objects their arguments hold.\"\"\"\n\n",
        f.name
    );
    b += &g.imports();
    let names: Vec<String> = std::iter::once(quote("Plan"))
        .chain(g.classes.iter().map(|n| quote(n)))
        .collect();
    b += &format!("\n{}", pytext::wrap(LINE, "__all__ = [", &names, "]"));
    for block in g.dicts.iter().chain([&plan]) {
        b += &format!("\n\n{block}");
    }
    Ok(b)
}

/// Returns the (wire name, parameter) tuples of fields.
fn field_pairs(fields: &[FieldDoc]) -> Result<Vec<String>> {
    fields
        .iter()
        .map(|f| Ok(format!("({}, {})", quote(&f.name), ident(&f.name)?)))
        .collect()
}

/// Returns an example, an operation's JSON object, as the call of a plan
/// that appends it: plan.text_replace(at="0A1B2C3D", select="a", with_="b").
fn python_call(example: &str) -> Result<String> {
    let bad = || format!("the example is no object that starts with its op: {example}");
    let object = example.strip_prefix('{').and_then(|e| e.strip_suffix('}'));
    // The members, and what stands outside strings in Python's words.
    let (mut members, mut depth) = (vec![String::new()], 0);
    for (i, piece) in object.ok_or_else(bad)?.split('"').enumerate() {
        let last = members.last_mut().ok_or_else(bad)?;
        if i % 2 == 1 {
            // An escaped quote would end the piece early.
            if piece.ends_with('\\') {
                return Err(bad());
            }
            *last += &format!("\"{piece}\"");
            continue;
        }
        let words = [("true", "True"), ("false", "False"), ("null", "None")];
        let piece = words
            .iter()
            .fold(piece.to_string(), |p, (a, b)| p.replace(a, b));
        for c in piece.chars() {
            match c {
                '[' | '{' => depth += 1,
                ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    members.push(String::new());
                    continue;
                }
                _ => {}
            }
            members.last_mut().ok_or_else(bad)?.push(c);
        }
    }
    let mut pairs = Vec::new();
    for m in &members {
        let (key, value) = m.trim().split_once("\": ").ok_or_else(bad)?;
        pairs.push((key.trim_start_matches('"'), value));
    }
    let (first, rest) = pairs.split_first().ok_or_else(bad)?;
    if first.0 != "op" {
        return Err(bad());
    }
    let args: Vec<String> = (rest.iter())
        .map(|(k, v)| Ok(format!("{}={v}", ident(k)?)))
        .collect::<Result<_>>()?;
    let name = ident(first.1.trim_matches('"'))?;
    Ok(format!("plan.{name}({})", args.join(", ")))
}

/// Says where an object goes: "One object of edits in text.revise".
fn object_place(owner: &str, f: &FieldDoc) -> String {
    if f.name.is_empty() {
        return f.object.into();
    }
    let owner = if owner == "plan" { "a plan" } else { owner };
    let what = if separator(f) == "[]." {
        "One object of"
    } else {
        "The object"
    };
    format!("{what} {} in {owner}", f.name)
}

/// Returns the functional form of a TypedDict.
fn functional(name: &str, keys: &[String], total: &str) -> String {
    format!(
        "{name} = TypedDict({}, {{\n    {},\n}}{total})\n",
        quote(name),
        keys.join(",\n    ")
    )
}

impl Generator {
    /// Returns the import lines for the names used so far.
    fn imports(&self) -> String {
        let names: Vec<&str> = TYPING
            .into_iter()
            .filter(|n| self.used.contains(n))
            .collect();
        let typing = if names.is_empty() {
            String::new()
        } else {
            format!("from typing import {}\n\n", names.join(", "))
        };
        let json = if self.used.contains("Json") {
            "from .._types import Json\n"
        } else {
            ""
        };
        format!("{typing}from .._plan import Plan as _Plan\n{json}")
    }

    /// Returns the class Plan of a format.
    fn plan_class(&mut self, f: &Format) -> Result<String> {
        let mut settings = f.settings.clone();
        settings.push(FieldDoc {
            name: "base".into(),
            type_: "string".into(),
            doc: "The base hash of the document the plan was written for; the plan is refused on any other.".into(),
            ..Default::default()
        });
        settings.push(FieldDoc {
            name: "contract".into(),
            type_: "integer".into(),
            doc: "The contract version the plan is written to.".into(),
            ..Default::default()
        });
        let params = self.params("plan", &settings)?;
        let about = cli::OpDoc {
            name: format!("{} plan: operations applied in order, all or none.", f.name),
            summary: "Each method appends one operation and returns the plan.".into(),
            fields: settings,
            ..Default::default()
        };
        let mut b = String::from("class Plan(_Plan):\n") + &doc("    ", &cli::op_help(&about));
        b += &format!("\n    format = {}\n\n", quote(f.name));
        b += &pytext::wrap(LINE, "    def __init__(", &params, ") -> None:");
        let mut args = vec!["base=base".to_string(), "contract=contract".to_string()];
        if !f.settings.is_empty() {
            args.insert(
                0,
                format!(
                    "settings={}",
                    pytext::tuple(&field_pairs(&f.settings)?).join(", ")
                ),
            );
        }
        b += &pytext::wrap(LINE, "        super().__init__(", &args, ")");
        let mut seen = HashMap::new();
        for op in &f.ops {
            let name = ident(&op.name)?;
            if RESERVED.contains(&name.as_str()) {
                return Err(format!(
                    "operation {}: {name} is a name of the base class",
                    op.name
                ));
            }
            if let Some(other) = seen.insert(name.clone(), &op.name) {
                return Err(format!(
                    "operations {other} and {} are both the method {name}",
                    op.name
                ));
            }
            let mut pairs = field_pairs(&op.fields)?;
            pairs.insert(0, quote(&op.name));
            b += "\n";
            b += &pytext::wrap(
                LINE,
                &format!("    def {name}("),
                &self.params(&op.name, &op.fields)?,
                ") -> \"Plan\":",
            );
            let op = cli::OpDoc {
                example: python_call(&op.example)?,
                ..op.clone()
            };
            b += &doc("        ", &cli::op_help(&op));
            b += &pytext::wrap(LINE, "        return self._op(", &pairs, ")");
        }
        Ok(b)
    }

    /// Returns the parameters of a method that takes fields: self, then
    /// keyword-only the required ones before the rest.
    fn params(&mut self, owner: &str, fields: &[FieldDoc]) -> Result<Vec<String>> {
        if fields.is_empty() {
            return Ok(vec!["self".into()]);
        }
        let (mut required, mut optional) = (vec!["self".to_string(), "*".to_string()], Vec::new());
        let mut seen = HashSet::from(["self".to_string()]);
        for f in fields {
            let name = ident(&f.name).map_err(|e| format!("{owner}: {e}"))?;
            if !seen.insert(name.clone()) {
                return Err(format!(
                    "{owner}: {} is the parameter {name} of another field",
                    f.name
                ));
            }
            let typ = self.field_type(owner, f)?;
            if f.required {
                required.push(format!("{name}: {typ}"));
            } else {
                self.used.insert("Optional");
                optional.push(format!("{name}: Optional[{typ}] = None"));
            }
        }
        required.extend(optional);
        Ok(required)
    }

    /// Returns the Python type of a field of owner.
    fn field_type(&mut self, owner: &str, f: &FieldDoc) -> Result<String> {
        word(f)
            .and_then(|w| self.word_type(owner, f, &w))
            .map_err(|e| format!("{owner}: field {}: {e}", f.name))
    }

    /// Returns the Python type of a type word of `help <op>`.
    fn word_type(&mut self, owner: &str, f: &FieldDoc, word: &Word) -> Result<String> {
        let (typ, uses): (String, &[&'static str]) = match word {
            Word::Str | Word::Arrowhead => ("str".into(), &[]),
            Word::Names(names) => (literal(names), &["Literal"]),
            Word::Bool => ("bool".into(), &[]),
            Word::Int => ("int".into(), &[]),
            Word::Num => ("float".into(), &[]),
            Word::Json => ("Json".into(), &["Json"]),
            Word::Object if f.fields.is_empty() => ("Json".into(), &["Json"]),
            Word::Object if f.object.is_empty() => {
                let name = class(&[owner, &f.name]);
                (self.typed_dict(&name, owner, f)?, &[])
            }
            Word::Object => (self.kind(owner, f)?, &[]),
            // A str is a Sequence of str: the type checker shall refuse it.
            Word::List(item) if **item == Word::Str => (
                "Union[List[str], Tuple[str, ...]]".into(),
                &["Union", "List", "Tuple"],
            ),
            Word::List(item) => (
                format!("Sequence[{}]", self.word_type(owner, f, item)?),
                &["Sequence"],
            ),
            Word::Map(item) => (
                format!("Mapping[str, {}]", self.word_type(owner, f, item)?),
                &["Mapping"],
            ),
            Word::Any(all) => {
                // Beside str, a str needs no refusing.
                let lone = !all.contains(&Word::Str);
                let one = |w: &Word| match w {
                    Word::List(item) if !lone && **item == Word::Str => {
                        self.used.insert("Sequence");
                        Ok("Sequence[str]".to_string())
                    }
                    _ => self.word_type(owner, f, w),
                };
                let all = all.iter().map(one).collect::<Result<Vec<_>>>()?;
                (format!("Union[{}]", all.join(", ")), &["Union"])
            }
        };
        self.used.extend(uses);
        Ok(typ)
    }

    /// Defines the kind of object f holds, unless it is there, and returns
    /// its name: a TypedDict, or a union of one for each of its forms.
    fn kind(&mut self, owner: &str, f: &FieldDoc) -> Result<String> {
        let name = f.object.to_string();
        if self.kinds.known(f)? {
            return Ok(name);
        }
        let whole = FieldDoc {
            fields: held(f),
            name: String::new(),
            doc: String::new(),
            ..f.clone()
        };
        if f.forms.is_empty() {
            return self.typed_dict(&name, owner, &whole);
        }
        let mut all = Vec::new();
        for form in f.forms {
            let one = FieldDoc {
                fields: form_fields(&whole.fields, form)?,
                ..whole.clone()
            };
            all.push(self.typed_dict(&class(&[&name, form.0[0]]), owner, &one)?);
        }
        self.define(&name, owner, f)?;
        self.used.insert("Union");
        let head = format!("# {name}: one of its forms.\n{name} = ");
        self.dicts
            .push(head + &pytext::wrap(LINE, "Union[", &all, "]"));
        Ok(name)
    }

    /// Takes a name of the module for the object f of owner holds.
    fn define(&mut self, name: &str, owner: &str, f: &FieldDoc) -> Result<()> {
        let place = format!("{owner} {}", f.name);
        if let Some(other) = self.defined.insert(name.into(), place) {
            return Err(format!(
                "{other} and {owner} {} are both the class {name}",
                f.name
            ));
        }
        self.classes.push(name.into());
        Ok(())
    }

    /// Defines the TypedDict name of the object field f of owner holds, after
    /// those its own fields need, and returns name. Required keys, and
    /// optional ones that are reserved words, are in the functional form.
    fn typed_dict(&mut self, name: &str, owner: &str, f: &FieldDoc) -> Result<String> {
        let prefix = if f.name.is_empty() {
            String::new()
        } else {
            format!("{}{}", f.name, separator(f))
        };
        let (mut required, mut reserved, mut optional) = (Vec::new(), Vec::new(), Vec::new());
        let mut seen = HashSet::new();
        for sub in &f.fields {
            let key = sub
                .name
                .strip_prefix(&prefix)
                .filter(|k| !k.is_empty() && !k.contains(['.', '[', ']']));
            let key = key.ok_or_else(|| format!("{} is no key of {}", sub.name, f.name))?;
            if !seen.insert(key) {
                return Err(format!("the key {key} is there twice"));
            }
            let typ = self.field_type(owner, sub)?;
            if sub.required {
                required.push(format!("{}: {typ}", quote(key)));
                continue;
            }
            match ident(key)? {
                i if i == key => optional.push(format!("{key}: {typ}")),
                i if i.strip_suffix('_') == Some(key) => {
                    reserved.push(format!("{}: {typ}", quote(key)))
                }
                _ => return Err(format!("the optional key {key:?} is no Python name")),
            }
        }
        self.define(name, owner, f)?;
        self.used.insert("TypedDict");
        // The functional form takes no docstring: a comment says what it is.
        let comment = format!("# {}.\n", object_place(owner, f));
        if reserved.is_empty() && optional.is_empty() {
            self.dicts.push(comment + &functional(name, &required, ""));
            return Ok(name.into());
        }
        if required.is_empty() && optional.is_empty() {
            self.dicts
                .push(comment + &functional(name, &reserved, ", total=False"));
            return Ok(name.into());
        }
        let mut bases = Vec::new();
        for (keys, kind, total) in [
            (&required, "Required", ""),
            (&reserved, "Reserved", ", total=False"),
        ] {
            if !keys.is_empty() {
                let base = format!("_{}{kind}", title(name));
                self.dicts.push(functional(&base, keys, total));
                bases.push(base);
            }
        }
        if bases.is_empty() {
            bases.push("TypedDict".into());
        }
        let fields = words::trim_paths(&f.fields, &prefix);
        let about = cli::OpDoc {
            name: object_place(owner, f),
            summary: f.doc.clone(),
            fields,
            ..Default::default()
        };
        let mut b = format!(
            "class {name}({}, total=False):\n{}",
            bases.join(", "),
            doc("    ", &cli::op_help(&about))
        );
        if !optional.is_empty() {
            b += &format!("\n    {}\n", optional.join("\n    "));
        }
        self.dicts.push(b);
        Ok(name.into())
    }
}
