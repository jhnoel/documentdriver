//! The .d.ts file of a format: its methods' types, and one interface per
//! operation of a plan and per object a field holds.
use crate::js::{Method, union};
use crate::py_plan::{counted, separator, value_names};
use crate::pytext::{class, title};
use crate::tables::Format;
use crate::*;
use cli::FieldDoc;
use std::collections::HashSet;

/// Writes the interfaces of one module.
struct Typer {
    names: HashSet<String>,
    decls: Vec<String>,
}

/// What the files option of a method is.
pub const FILES_DOC: &str = "The files the input names, by plain file name.";

/// What a method of a shape makes.
fn shape_doc(shape: &str) -> &'static str {
    match shape {
        "apply" => "The result's document is a new one; this one never changes.",
        "create" => "The result's document is the new one.",
        "file" => "The result's content is the file made.",
        _ => "",
    }
}

/// Returns what a method does: its summary, what it makes and the command's
/// help, or for a variant where that is, as a link in a doc comment.
pub fn method_doc(m: &Method, link: bool) -> String {
    let summary = format!("{}.", m.summary);
    if !m.see.is_empty() {
        return if link {
            format!("{summary} See {{@link {}}}.", m.see)
        } else {
            format!("{summary} See help({:?}).", m.see)
        };
    }
    [&summary, shape_doc(m.shape), &m.help]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Reports whether text has name as a whole word.
fn mentions(text: &str, name: &str) -> bool {
    text.split(|c: char| c != '_' && !c.is_ascii_alphanumeric())
        .any(|w| w == name)
}

/// Returns the .d.ts file of a format.
pub fn declarations(f: &Format, ms: &[Method]) -> Result<String> {
    let own = [
        "Applied",
        "Created",
        "Document",
        "EditResult",
        "Engine",
        "Files",
        "Json",
        "Op",
        "Output",
        "Plan",
        "Result",
        "Source",
    ];
    let mut t = Typer {
        names: own.map(String::from).into(),
        decls: Vec::new(),
    };
    let (mut body, mut surface) = (String::new(), String::new());
    for m in ms {
        let options = t.options_type(m)?;
        let mut params: Vec<String> = m
            .args
            .iter()
            .map(|a| format!("{}{}: {}", a.name, if a.optional { "?" } else { "" }, a.typ))
            .collect();
        params.push(format!("options?: {options}"));
        let doc = method_doc(m, true);
        let sig = format!(
            "{}({}): Promise<{}>;\n",
            m.name,
            params.join(", "),
            m.result
        );
        if m.function() {
            surface += &format!("\n{}export function {sig}", comment("", &doc));
        } else {
            body += &format!("\n{}  {sig}", comment("  ", &doc));
        }
    }
    let option_types = t.decls.len();
    let plan = comment(
        "",
        "A plan: operations that apply together or not at all, in order. Its keys are the program's own.",
    ) + "export interface Plan {\n"
        + &t.fields("plan", &f.settings, "")?
        + &comment(
            "  ",
            "The base of the document the plan was made for; the program refuses another.",
        )
        + "  base?: string;\n"
        + &comment("  ", "The version of the contract the plan follows.")
        + "  contract?: number;\n  ops: readonly Op[];\n}\n";
    let mut ops = Vec::new();
    for op in &f.ops {
        let name = t.define(&[&op.name])?;
        let at = t.decls.len();
        let fields = t.fields(&op.name, &op.fields, "")?;
        let head = comment("", &cli::op_help(op));
        t.decls.insert(
            at,
            format!(
                "{head}export interface {name} {{\n  op: {:?};\n{fields}}}\n",
                op.name
            ),
        );
        ops.push(name);
    }
    let mut imports = vec![
        "Applied",
        "BaseDocument",
        "CallOptions",
        "EditResult",
        "Engine",
        "Json",
        "Result",
        "Source",
    ];
    let all = [&body, &surface, &t.decls.concat(), &plan]
        .map(String::as_str)
        .join(" ");
    imports.extend(
        ["Created", "Files", "Output"]
            .iter()
            .filter(|n| mentions(&all, n)),
    );
    imports.sort_unstable();
    let name = f.name;
    Ok(format!(
        "\nimport type {{ {} }} from \"./lib/types.js\";\n",
        imports.join(", ")
    ) + "import { BaseDocument as Base } from \"./lib/types.js\";\n\n"
        + &comment(
            "",
            &format!(
                "A .{name} document that never changes: a call returns facts, or a new document."
            ),
        )
        + "export class Document extends Base {\n  private constructor();\n"
        + &format!(
            "  static readonly format: \"{name}\";\n  readonly format: \"{name}\";\n{body}}}\n\n"
        )
        + &comment("", "Opens a document: reads the whole source, once.")
        + "export function open(source: Source, options?: CallOptions & { engine?: Engine }): Promise<Document>;\n\n"
        + &comment(
            "",
            "What it says without a topic is how to work with this format in JavaScript: start there. With a method it is what that does, and with a topic (\"ops\" lists the operations) or an operation what a plan holds.",
        )
        + "export function help(topic?: string, options?: CallOptions & { engine?: Engine }): Promise<string>;\n"
        + &format!(
            "{surface}\n{}\n{plan}\n",
            t.decls[..option_types].join("\n")
        )
        + &comment("", "One operation of a plan, by its op.")
        + &format!(
            "export type Op =\n  | {};\n\n{}",
            ops.join("\n  | "),
            t.decls[option_types..].join("\n")
        ))
}

impl Typer {
    /// Defines the options of a method and returns their type. A variant
    /// that takes the same ones shares them.
    fn options_type(&mut self, m: &Method) -> Result<String> {
        let name = title(if m.see.is_empty() { &m.name } else { &m.see }) + "Options";
        let files = m.function() || m.shape.starts_with("apply");
        if m.flags.is_empty() && !files {
            return Ok("CallOptions".into());
        }
        if !self.names.insert(name.clone()) {
            return if m.see.is_empty() {
                Err(format!("the type {name} is there twice"))
            } else {
                Ok(name)
            };
        }
        let mut b = format!("export interface {name} extends CallOptions {{\n");
        for f in &m.flags {
            b += &format!("{}  {}?: {};\n", comment("  ", &f.doc), f.name, f.typ);
        }
        if files {
            b += &(comment("  ", FILES_DOC) + "  files?: Files;\n");
        }
        if m.function() {
            b += &(comment(
                "  ",
                "The settings to run with, which the document made keeps.",
            ) + "  engine?: Engine;\n");
        }
        self.decls.push(b + "}\n");
        Ok(name)
    }

    /// Takes the interface name of a path: edits[] of text.revise is
    /// TextReviseEdits.
    fn define(&mut self, path: &[&str]) -> Result<String> {
        let name = class(path);
        if name.is_empty() || !self.names.insert(name.clone()) {
            return Err(format!("{path:?}: the type name {name:?} is taken"));
        }
        Ok(name)
    }

    /// Returns the members of an interface, required ones first; prefix is
    /// what the fields' paths start with.
    fn fields(&mut self, owner: &str, fields: &[FieldDoc], prefix: &str) -> Result<String> {
        let mut b = String::new();
        for required in [true, false] {
            for f in fields.iter().filter(|f| f.required == required) {
                let k = f
                    .name
                    .strip_prefix(prefix)
                    .ok_or_else(|| format!("{} is no key of {prefix}", f.name))?;
                let word = |c: u8| c == b'_' || c.is_ascii_lowercase() || c.is_ascii_digit();
                if !k.bytes().all(word) || !k.starts_with(|c: char| c.is_ascii_lowercase()) {
                    return Err(format!("{owner}: the key {k:?} has no form"));
                }
                let typ = self
                    .word(owner, f, &f.type_)
                    .map_err(|e| format!("{owner}: field {}: {e}", f.name))?;
                let mut doc = f.doc.trim().to_string();
                if !f.default.is_empty() {
                    doc += &format!("\nDefault: {}.", f.default);
                }
                b += &format!(
                    "{}  {k}{}: {typ};\n",
                    comment("  ", &doc),
                    if required { "" } else { "?" }
                );
            }
        }
        Ok(b)
    }

    /// Returns the type of a type word for field f. A word outside the table
    /// is an error.
    fn word(&mut self, owner: &str, f: &FieldDoc, word: &str) -> Result<String> {
        if let Some(mut item) = word.strip_prefix("list of ") {
            if let Some(many) = counted(item) {
                item = many
                    .strip_suffix('s')
                    .filter(|s| !s.is_empty())
                    .unwrap_or(many);
            }
            let typ = self.word(owner, f, item)?;
            return Ok(if typ.contains(' ') {
                format!("readonly ({typ})[]")
            } else {
                format!("readonly {typ}[]")
            });
        }
        let typ = match word {
            "string" | "address" | "workbook|sheet:Name" => "string",
            "boolean" => "boolean",
            "integer" | "number" | "points" | "point" => "number",
            "value" => "Json",
            "address or list of addresses" | "html, or a list of html" => {
                "string | readonly string[]"
            }
            "rows of values" => "readonly (readonly Json[])[]",
            r#"object|"none""# => r#""none" | { readonly [key: string]: Json }"#,
            _ => "",
        };
        let types = [
            "string", "address", "boolean", "integer", "number", "points", "point", "value",
            "object", "html",
        ];
        let names = typ.is_empty() && value_names(word, &types);
        if !f.enum_.is_empty() {
            return if typ == "string" || names {
                Ok(union(&f.enum_))
            } else {
                Err(format!("allowed values on the type {word:?}"))
            };
        }
        match word {
            _ if !typ.is_empty() => Ok(typ.into()),
            _ if names => Ok(union(&word.split('|').collect::<Vec<_>>())),
            "object" if f.fields.is_empty() => Ok("Json".into()),
            "object" => {
                let name = self.define(&[owner, &f.name])?;
                let at = self.decls.len();
                let fields =
                    self.fields(owner, &f.fields, &format!("{}{}", f.name, separator(f)))?;
                let head = comment("", &format!("{} of {owner}.", f.name));
                self.decls.insert(
                    at,
                    format!("{head}export interface {name} {{\n{fields}}}\n"),
                );
                Ok(name)
            }
            _ => Err(format!(
                "the type word {word:?} is not in the table of docs/js-sdk-design.md, section 4"
            )),
        }
    }
}

/// Returns text as a JSDoc comment, each line after indent.
fn comment(indent: &str, text: &str) -> String {
    let text = text.trim().replace("*/", "*\u{200b}/");
    if text.is_empty() {
        return String::new();
    }
    if !text.contains('\n') {
        return format!("{indent}/** {text} */\n");
    }
    let lines: String = text
        .split('\n')
        .map(|l| format!("{}\n", format!("{indent} * {l}").trim_end_matches(' ')))
        .collect();
    format!("{indent}/**\n{lines}{indent} */\n")
}
