use crate::*;
use std::any::TypeId;
use std::collections::HashMap;

/// One operation in the reference a format's op table generates.
#[derive(Clone, Default, Debug)]
pub struct OpDoc {
    /// The operation name.
    pub name: String,
    /// One line or paragraph about it.
    pub summary: String,
    /// Its plan fields.
    pub fields: Vec<FieldDoc>,
    /// Its validation rules, as sentences.
    pub rules: Vec<String>,
    /// What of a document it refuses, as [`Refusal::help`] says it.
    pub refuses: Vec<String>,
    /// The operation as a plan holds it, or "".
    pub example: String,
}

/// The example of the operation `op` among `examples`, one JSON object a
/// line that starts with its op, or "" when there is none.
pub fn example(examples: &str, op: &str) -> String {
    let start = format!("{{\"op\": \"{op}\"");
    let line = examples.lines().find(|l| l.starts_with(&start));
    line.unwrap_or_default().to_string()
}

/// One field of an operation.
#[derive(Clone, Default, Debug)]
pub struct FieldDoc {
    pub name: String,
    /// The type's name for a plan's reader (Go's `Type`).
    pub type_: String,
    pub doc: String,
    pub required: bool,
    pub default: String,
    pub enum_: Vec<String>,
    /// The fields of the object the field holds, or of each object in its
    /// list, named by path (`edits[].select`, `box.width`); empty for any
    /// other type.
    pub fields: Vec<FieldDoc>,
    /// The name of the object's kind, which fields that hold the same one
    /// share ("Color"); "" for an object only this field holds.
    pub object: &'static str,
    /// The sets of fields the object takes, when not every one goes with
    /// every other.
    pub forms: &'static [Form],
}

/// One set of fields an object takes: those it needs, and those it may
/// have besides.
pub type Form = (&'static [&'static str], &'static [&'static str]);

/// What an object with a wire form of its own holds, for the reference: a
/// plan type's `help_object`.
#[derive(Clone, Default, Debug)]
pub struct ObjectHelp {
    /// `FieldDoc::object`.
    pub name: &'static str,
    /// Its fields, named by path from the object.
    pub fields: Vec<FieldDoc>,
    /// `FieldDoc::forms`.
    pub forms: &'static [Form],
}

/// A field of an [`ObjectHelp`] that no struct declares: optional, unless
/// its type word starts with `!`.
pub fn field_doc(name: &str, type_: &str, doc: &str) -> FieldDoc {
    FieldDoc {
        name: name.into(),
        type_: type_.trim_start_matches('!').into(),
        doc: doc.into(),
        required: type_.starts_with('!'),
        ..FieldDoc::default()
    }
}

impl FieldDoc {
    /// What the field takes: its values when they are enumerated, or its
    /// type.
    pub fn kind(&self) -> String {
        if self.enum_.is_empty() {
            return self.type_.clone();
        }
        let list = if self.type_.starts_with("list of ") {
            "list of "
        } else {
            ""
        };
        format!("{list}{}", self.enum_.join("|"))
    }

    /// The field with the object it holds: its kind's name, and its fields
    /// named from the object.
    pub fn holding(self, object: &'static str, fields: Vec<FieldDoc>) -> FieldDoc {
        let sep = object_separator(&self.type_).unwrap_or(".");
        FieldDoc {
            fields: under(&format!("{}{sep}", self.name), fields),
            object,
            ..self
        }
    }
}

/// The fields under the path prefix, at every depth.
fn under(prefix: &str, fields: Vec<FieldDoc>) -> Vec<FieldDoc> {
    let one = |f: FieldDoc| FieldDoc {
        name: format!("{prefix}{}", f.name),
        fields: under(prefix, f.fields),
        ..f
    };
    fields.into_iter().map(one).collect()
}

/// Names a field's type for the reference.
pub type TypeNamer<'a> = &'a dyn Fn(&Type) -> String;

/// Describes the plan fields of a spec struct from its tags: json (the
/// name), doc, default, enum (comma-separated; an entry "a=b" documents
/// a) and type (the type's name, when the Rust type does not say it).
/// type_name names a field's type for the reference; None uses type_name.
/// A field whose type's name holds the word "object" also lists the fields
/// of that object: its struct's, or those of its own `help_object`.
pub fn field_docs(spec: &dyn PlanStruct, type_namer: Option<TypeNamer<'_>>) -> Vec<FieldDoc> {
    docs(
        &spec.plan_fields(),
        type_namer.unwrap_or(&type_name),
        "",
        &mut vec![spec.plan_type_id()],
    )
}

/// field_docs for the fields named under prefix. seen holds the struct
/// types being described, so a type that holds itself is listed once.
fn docs(
    fields: &[Field],
    namer: TypeNamer<'_>,
    prefix: &str,
    seen: &mut Vec<TypeId>,
) -> Vec<FieldDoc> {
    let mut out = Vec::new();
    for f in fields {
        if f.name == "op" {
            continue;
        }
        let t = (f.ty)();
        let mut fd = FieldDoc {
            name: format!("{prefix}{}", f.name),
            type_: f
                .tag
                .lookup("type")
                .map_or_else(|| namer(&t), str::to_string),
            doc: f.tag.get("doc").to_string(),
            required: f.required || f.needed,
            ..FieldDoc::default()
        };
        if let Some(def) = f.tag.lookup("default")
            && def != "null"
        {
            fd.default = def.to_string();
        }
        let variants = f.tag.get("enum");
        if !variants.is_empty() {
            fd.enum_ = variants
                .split(',')
                .map(|e| e.split('=').next().unwrap_or(e).to_string())
                .collect();
        }
        if let Some((sub, sep)) = object_of(&t, &fd.type_)
            && !seen.contains(&sub.id)
        {
            seen.push(sub.id);
            let path = format!("{}{sep}", fd.name);
            if let Some(o) = (sub.object)() {
                fd.fields = under(&path, o.fields);
                (fd.object, fd.forms) = (o.name, o.forms);
            } else {
                fd.fields = docs(&sub.fields(), namer, &path, seen);
            }
            seen.pop();
        }
        out.push(fd);
    }
    out
}

/// What stands between the path of a field whose type is typ and a key of
/// the object it holds: "[]." when it is in a list, "." when it is not;
/// None for a type that holds none.
pub fn object_separator(typ: &str) -> Option<&'static str> {
    if typ.contains("list of object") {
        return Some("[].");
    }
    let mut words = typ.split(|c: char| !c.is_ascii_alphanumeric());
    words.any(|w| w == "object").then_some(".")
}

/// Returns the type of the object a field of type t holds when the
/// reference's name for it, typ, holds one, with its separator.
fn object_of(t: &Type, typ: &str) -> Option<(Type, &'static str)> {
    let sep = object_separator(typ)?;
    let mut t = t.held();
    if (t.object)().is_none() && sep == "[]." {
        if t.kind != TypeKind::Slice {
            return None;
        }
        t = t.elem()?.held();
    }
    let known =
        (t.object)().is_some() || t.kind == TypeKind::Struct && !t.custom && !t.fields().is_empty();
    known.then_some((t, sep))
}

/// Names a plan type as a plan reader sees it.
pub fn type_name(t: &Type) -> String {
    if let Some(help) = &t.help {
        return help.clone();
    }
    let elem = || {
        t.elem()
            .map_or_else(|| "value".to_string(), |e| type_name(&e))
    };
    match t.kind {
        TypeKind::Pointer => elem(),
        TypeKind::String => "string".to_string(),
        TypeKind::Bool => "boolean".to_string(),
        TypeKind::Int => "integer".to_string(),
        TypeKind::Float => "number".to_string(),
        TypeKind::Slice => format!("list of {}", elem()),
        TypeKind::Array => format!("list of {} {}s", t.len, elem()),
        // An optional field (Opt) is named by what it holds.
        TypeKind::Struct if t.elem().is_some() => elem(),
        TypeKind::Map => format!("object of {}s", elem()),
        TypeKind::Struct => "object".to_string(),
        TypeKind::Any => "value".to_string(),
    }
}

/// The fields of an operation on one line, required ones first and optional
/// ones in brackets; with values, the values of a required one that has few.
fn op_fields(op: &OpDoc, values: bool) -> String {
    let names = |required: bool| -> Vec<String> {
        let of = op.fields.iter().filter(|f| f.required == required);
        of.map(
            |f| match values && required && (1..4).contains(&f.enum_.len()) {
                true => format!("{} ({})", f.name, f.enum_.join("|")),
                false => f.name.clone(),
            },
        )
        .collect()
    };
    let mut line = names(true).join(", ");
    let opt = names(false);
    if !opt.is_empty() {
        if !line.is_empty() {
            line.push(' ');
        }
        line += &format!("[{}]", opt.join(", "));
    }
    line
}

/// The operations of ops called names, each on a line with its fields, in
/// the order of names.
pub fn op_lines(names: &[&str], ops: &[OpDoc]) -> String {
    let named = |name: &&str| ops.iter().find(|op| op.name == *name);
    let line = |op: &OpDoc| format!("  {}: {}\n", op.name, op_fields(op, true));
    names.iter().filter_map(named).map(line).collect()
}

/// The `help ops` text: every operation on one line with its fields,
/// required ones first and optional ones in brackets.
pub fn ops_help(tool: &str, intro: &str, ops: &[OpDoc]) -> String {
    let mut b = String::new();
    if !intro.is_empty() {
        b += gostd::strings::trim_space(intro);
        b += "\n\n";
    }
    let width = ops
        .iter()
        .map(|op| op.name.chars().count())
        .max()
        .unwrap_or(0);
    for op in ops {
        let line = op_fields(op, false);
        b += &format!("{:<width$}  {line}\n", op.name);
    }
    b += &format!(
        "\n`{}` gives one operation's fields, types and rules.\n",
        spell(tool, "help <op>")
    );
    b
}

/// The `help <op>` text. An object whose fields are those of one before it
/// refers to that one.
pub fn op_help(op: &OpDoc) -> String {
    let mut b = format!("{}\n", op.name);
    if !op.summary.is_empty() {
        b += &format!("\n{}\n", gostd::strings::trim_space(&op.summary));
    }
    if !op.example.is_empty() {
        b += &format!("\nexample:\n  {}\n", op.example);
    }
    if !op.fields.is_empty() {
        b += "\nfields:\n";
    }
    b += &fields_help(&op.fields);
    if !op.rules.is_empty() {
        b += "\nrules:\n";
        for r in &op.rules {
            b += &format!("  {r}\n");
        }
    }
    if !op.refuses.is_empty() {
        b += "\nrefuses (operation_failed at at, unless said):\n";
        for r in &op.refuses {
            b += &format!("  {r}\n");
        }
    }
    b
}

/// The lines of a reference for fields, one for each and for those of the
/// objects they hold.
pub fn fields_help(fields: &[FieldDoc]) -> String {
    let (mut b, mut seen) = (String::new(), HashMap::new());
    for f in fields {
        write_field_help(&mut b, f, "  ", 18, &mut seen);
    }
    b
}

/// The fields with their paths counted from the object that holds them, whose
/// own path has n bytes.
fn relative(fields: &[FieldDoc], n: usize) -> Vec<FieldDoc> {
    let one = |f: &FieldDoc| FieldDoc {
        name: f.name[n..].to_string(),
        fields: relative(&f.fields, n),
        ..f.clone()
    };
    fields.iter().map(one).collect()
}

/// Writes one field's line of `help <op>`, indented and padded to width,
/// then the fields of the object it holds, two spaces further in, or the
/// path of the field before it that has the same ones. seen holds that path
/// by the fields' text.
fn write_field_help(
    b: &mut String,
    f: &FieldDoc,
    indent: &str,
    width: usize,
    seen: &mut HashMap<String, String>,
) {
    let kind = f.kind();
    let need = if f.required {
        "required".to_string()
    } else if !f.default.is_empty() {
        format!("default {}", f.default)
    } else {
        "optional".to_string()
    };
    *b += &format!("{indent}{:<width$} {kind}, {need}", f.name);
    if !f.doc.is_empty() {
        *b += &format!(". {}", f.doc);
    }
    if !f.forms.is_empty() {
        *b += &format!(" It takes {}.", forms(f.forms));
    }
    if f.fields.len() > 1 {
        let block = format!("{:?}", relative(&f.fields, f.name.len()));
        if let Some(same) = seen.get(&block) {
            *b += &format!(" Its fields are those of {same}.\n");
            return;
        }
        seen.insert(block, f.name.clone());
    }
    b.push('\n');
    for sub in &f.fields {
        write_field_help(
            b,
            sub,
            &format!("{indent}  "),
            width.saturating_sub(2).max(1),
            seen,
        );
    }
}

/// Names the sets of fields an object takes: "hex; or scheme [mods]".
fn forms(forms: &[Form]) -> String {
    let one = |(needs, may): &Form| {
        let mut s = needs.join(", ");
        if !may.is_empty() {
            s += &format!(" [{}]", may.join(", "));
        }
        s
    };
    forms.iter().map(one).collect::<Vec<_>>().join("; or ")
}
