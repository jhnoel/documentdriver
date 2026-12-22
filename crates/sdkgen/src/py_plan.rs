//! Each format's plan builder, <format>/plan.py: one method per operation,
//! one TypedDict per object a field holds.
use crate::pytext::{class, doc, ident, literal, quote, title};
use crate::tables::Format;
use crate::*;
use cli::FieldDoc;
use std::collections::{HashMap, HashSet};

/// The public names of the base class Plan, which no operation may give.
const RESERVED: [&str; 6] = ["add", "ops", "base", "format", "to_dict", "to_json"];
/// The names of typing a module may import, in import order.
const TYPING: [&str; 6] = [
    "Literal",
    "Mapping",
    "Optional",
    "Sequence",
    "TypedDict",
    "Union",
];
/// The words that name a type: joined by |, they are a union of types and
/// not a list of values.
const TYPE_WORDS: [&str; 9] = [
    "string", "address", "boolean", "integer", "number", "points", "value", "object", "html",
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

/// What stands between the path of f and a key of the object it holds.
pub fn separator(f: &FieldDoc) -> &'static str {
    if f.type_.starts_with("list of ") {
        "[]."
    } else {
        "."
    }
}

/// Says where an object goes: "One object of edits in text.revise".
fn object_place(owner: &str, f: &FieldDoc) -> String {
    let owner = if owner == "plan" { "a plan" } else { owner };
    let what = if separator(f) == "[]." {
        "One object of"
    } else {
        "The object"
    };
    format!("{what} {} in {owner}", f.name)
}

/// Returns fields with prefix cut from their paths, at every depth.
fn trim_paths(fields: &[FieldDoc], prefix: &str) -> Vec<FieldDoc> {
    let cut = |f: &FieldDoc| FieldDoc {
        name: f.name.strip_prefix(prefix).unwrap_or(&f.name).to_string(),
        fields: trim_paths(&f.fields, prefix),
        ..f.clone()
    };
    fields.iter().map(cut).collect()
}

/// Reports whether a type word lists the values it allows (before|after).
pub fn value_names(word: &str, types: &[&str]) -> bool {
    word.contains('|')
        && word.split('|').all(|n| {
            !n.is_empty()
                && n.bytes().all(|c| c == b'_' || c.is_ascii_lowercase())
                && !types.contains(&n)
        })
}

/// Returns what a counted list holds: `2 numbers` is `numbers`.
pub fn counted(item: &str) -> Option<&str> {
    let (n, rest) = item.split_once(' ')?;
    (!n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) && !rest.is_empty()).then_some(rest)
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
            rules: Vec::new(),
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
            b += &doc("        ", &cli::op_help(op));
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
        self.word_type(owner, f, &f.type_)
            .map_err(|e| format!("{owner}: field {}: {e}", f.name))
    }

    /// Returns the Python type of a type word of `help <op>`. The table is
    /// closed: a word it does not hold is an error.
    fn word_type(&mut self, owner: &str, f: &FieldDoc, word: &str) -> Result<String> {
        if let Some(mut item) = word.strip_prefix("list of ") {
            if let Some(many) = counted(item) {
                // points is the one word that is a plural itself.
                item = if many == "points" {
                    many
                } else {
                    many.strip_suffix('s').unwrap_or(many)
                };
            }
            self.used.insert("Sequence");
            return Ok(format!("Sequence[{}]", self.word_type(owner, f, item)?));
        }
        let names = value_names(word, &TYPE_WORDS);
        if !f.enum_.is_empty() {
            if word != "string" && word != "address" && !names {
                return Err(format!("allowed values on the type {word:?}"));
            }
            self.used.insert("Literal");
            return Ok(literal(&f.enum_));
        }
        let (typ, uses): (&str, &[&'static str]) = match word {
            "string" | "address" | "workbook|sheet:Name" => ("str", &[]),
            "boolean" => ("bool", &[]),
            "integer" => ("int", &[]),
            "number" | "points" => ("float", &[]),
            "value" => ("Json", &["Json"]),
            "address or list of addresses" | "html, or a list of html" => {
                ("Union[str, Sequence[str]]", &["Union", "Sequence"])
            }
            "rows of values" => ("Sequence[Sequence[Json]]", &["Sequence", "Json"]),
            r#"object|"none""# => (
                r#"Union[Literal["none"], Mapping[str, Json]]"#,
                &["Union", "Literal", "Mapping", "Json"],
            ),
            "object" if f.fields.is_empty() => ("Json", &["Json"]),
            "object" => return self.typed_dict(owner, f),
            _ if names => {
                self.used.insert("Literal");
                return Ok(literal(&word.split('|').collect::<Vec<_>>()));
            }
            _ => {
                return Err(format!(
                    "the type word {word:?} is not in the table of docs/python-sdk-design.md, section 4"
                ));
            }
        };
        self.used.extend(uses);
        Ok(typ.into())
    }

    /// Defines the TypedDict of the object field f of owner holds, after
    /// those its own fields need, and returns its name. Required keys, and
    /// optional ones that are reserved words, are in the functional form.
    fn typed_dict(&mut self, owner: &str, f: &FieldDoc) -> Result<String> {
        let name = class(&[owner, &f.name]);
        let prefix = format!("{}{}", f.name, separator(f));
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
        if let Some(other) = self
            .defined
            .insert(name.clone(), format!("{owner} {}", f.name))
        {
            return Err(format!(
                "{other} and {owner} {} are both the class {name}",
                f.name
            ));
        }
        self.classes.push(name.clone());
        self.used.insert("TypedDict");
        // The functional form takes no docstring: a comment says what it is.
        let comment = format!("# {}.\n", object_place(owner, f));
        if reserved.is_empty() && optional.is_empty() {
            self.dicts.push(comment + &functional(&name, &required, ""));
            return Ok(name);
        }
        if required.is_empty() && optional.is_empty() {
            self.dicts
                .push(comment + &functional(&name, &reserved, ", total=False"));
            return Ok(name);
        }
        let mut bases = Vec::new();
        for (keys, kind, total) in [
            (&required, "Required", ""),
            (&reserved, "Reserved", ", total=False"),
        ] {
            if !keys.is_empty() {
                let base = format!("_{}{kind}", title(&name));
                self.dicts.push(functional(&base, keys, total));
                bases.push(base);
            }
        }
        if bases.is_empty() {
            bases.push("TypedDict".into());
        }
        let about = cli::OpDoc {
            name: object_place(owner, f),
            summary: f.doc.clone(),
            fields: trim_paths(&f.fields, &prefix),
            rules: Vec::new(),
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
        Ok(name)
    }
}
