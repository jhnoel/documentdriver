//! The .d.ts file of a format: its methods' types, and one interface per
//! operation of a plan and per object a field holds.
use crate::js::{Method, union};
use crate::pytext::{class, title};
use crate::tables::Format;
use crate::words::{Kinds, Word, form_fields, held, separator, word};
use crate::*;
use cli::FieldDoc;
use std::collections::HashSet;

/// Writes the interfaces of one module.
struct Typer {
    names: HashSet<String>,
    decls: Vec<String>,
    kinds: Kinds,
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
        kinds: Kinds::default(),
    };
    let (mut body, mut surface) = (String::new(), String::new());
    for m in ms {
        let options = t.options_type(m)?;
        let mut params: Vec<String> = m
            .args
            .iter()
            .map(|a| format!("{}{}: {}", a.name, if a.optional { "?" } else { "" }, a.typ))
            .collect();
        let needed = m.flags.iter().any(|f| !f.optional);
        params.push(format!(
            "options{}: {options}",
            if needed { "" } else { "?" }
        ));
        let doc = method_doc(m, true);
        let mut sig = format!(
            "{}({}): Promise<{}>;\n",
            m.name,
            params.join(", "),
            m.result
        );
        if let [a] = &m.args[..]
            && a.kind == "place"
        {
            // The argument is short for an option, so the options may come
            // alone, and need not have the one it stands for. One signature,
            // not two: what embed.d.ts makes of a method infers from one.
            let given = match m.flags.iter().find(|f| f.name == a.name) {
                Some(f) => format!("Omit<{options}, {:?}>", f.name),
                None => options.clone(),
            };
            sig = format!(
                "{}(...given: [options{}: {options}] | [{}: {}, options?: {given}]): Promise<{}>;\n",
                m.name,
                if needed { "" } else { "?" },
                a.name,
                a.typ,
                m.result,
            );
        }
        if let [a] = &m.args[..]
            && m.function()
            && a.optional
        {
            // The options may come alone, as above.
            sig = format!(
                "{}(...given: [options?: {options}] | [{}: {} | undefined, options?: {options}]): Promise<{}>;\n",
                m.name, a.name, a.typ, m.result,
            );
        }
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
        + "/** Several topics in one call. One there is no help on is then a line that names the nearest. */\n"
        + "export function help(...topics: [...string[], CallOptions & { engine?: Engine }]): Promise<string>;\n"
        + "export function help(...topics: string[]): Promise<string>;\n"
        + &format!(
            "/** This module, as the package's index has it. */\nexport * as {name} from \"./{name}.js\";\n{surface}\n{}\n{plan}\n",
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
            b += &format!(
                "{}  {}{}: {};\n",
                comment("  ", &f.doc),
                f.name,
                if f.optional { "?" } else { "" },
                f.typ
            );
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
                    .field_type(owner, f)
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

    /// Returns the type of field f.
    fn field_type(&mut self, owner: &str, f: &FieldDoc) -> Result<String> {
        self.word_type(owner, f, &word(f)?)
    }

    /// Returns the type of a type word of field f.
    fn word_type(&mut self, owner: &str, f: &FieldDoc, word: &Word) -> Result<String> {
        Ok(match word {
            Word::Str => "string".into(),
            Word::Names(names) => union(names),
            Word::Arrowhead => self.arrowhead(),
            Word::Bool => "boolean".into(),
            Word::Int | Word::Num => "number".into(),
            Word::Json => "Json".into(),
            Word::Object if f.fields.is_empty() => "Json".into(),
            Word::Object if f.object.is_empty() => {
                let name = self.define(&[owner, &f.name])?;
                let head = comment("", &format!("{} of {owner}.", f.name));
                let prefix = format!("{}{}", f.name, separator(f));
                self.interface(owner, &name, &head, &f.fields, &prefix)?;
                name
            }
            Word::Object => self.kind(owner, f)?,
            Word::List(item) => {
                let typ = self.word_type(owner, f, item)?;
                if typ.contains(' ') {
                    format!("readonly ({typ})[]")
                } else {
                    format!("readonly {typ}[]")
                }
            }
            Word::Map(item) => {
                let typ = self.word_type(owner, f, item)?;
                format!("{{ readonly [key: string]: {typ} }}")
            }
            Word::Any(all) => {
                let one = |w: &Word| self.word_type(owner, f, w);
                all.iter().map(one).collect::<Result<Vec<_>>>()?.join(" | ")
            }
        })
    }

    /// Defines the interface name with fields, after those they need.
    fn interface(
        &mut self,
        owner: &str,
        name: &str,
        head: &str,
        fields: &[FieldDoc],
        prefix: &str,
    ) -> Result<()> {
        let at = self.decls.len();
        let body = self.fields(owner, fields, prefix)?;
        self.decls
            .insert(at, format!("{head}export interface {name} {{\n{body}}}\n"));
        Ok(())
    }

    /// Defines the kind of object f holds, unless it is there, and returns
    /// its name: an interface, or a union of one for each of its forms, in
    /// which the other forms' keys are never there.
    fn kind(&mut self, owner: &str, f: &FieldDoc) -> Result<String> {
        if self.kinds.known(f)? {
            return Ok(f.object.into());
        }
        let name = self.define(&[f.object])?;
        let fields = held(f);
        if f.forms.is_empty() {
            let head = comment("", &format!("{name} of {owner} and others."));
            self.interface(owner, &name, &head, &fields, "")?;
            return Ok(name);
        }
        let at = self.decls.len();
        let mut all = Vec::new();
        for form in f.forms {
            let one = self.define(&[f.object, form.0[0]])?;
            let given = form_fields(&fields, form)?;
            let mut body = self.fields(owner, &given, "")?;
            for other in &fields {
                if !given.iter().any(|g| g.name == other.name) {
                    body += &format!("  {}?: never;\n", other.name);
                }
            }
            let head = comment("", &format!("A {name} given by {}.", form.0.join(", ")));
            self.decls
                .push(format!("{head}export interface {one} {{\n{body}}}\n"));
            all.push(one);
        }
        let head = comment("", &format!("{name}: one of its forms."));
        self.decls.insert(
            at,
            format!("{head}export type {name} =\n  | {};\n", all.join("\n  | ")),
        );
        Ok(name)
    }

    /// Defines the arrowheads, unless they are there, and returns the name.
    fn arrowhead(&mut self) -> String {
        let name = "Arrowhead".to_string();
        if self.names.insert(name.clone()) {
            let (kinds, sizes) = (
                r#""none" | "triangle" | "stealth" | "diamond" | "oval" | "arrow""#,
                r#""sm" | "med" | "lg""#,
            );
            let part = |k: &str| format!(r#"${{"" | ` {k}=${{{sizes}}}`}}"#);
            self.decls.push(format!(
                "{}export type {name} = `${{{kinds}}}{}{}`;\n",
                comment(
                    "",
                    "An arrowhead: its kind, then its width and length when not medium."
                ),
                part("w"),
                part("len")
            ));
        }
        name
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
