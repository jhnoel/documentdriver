use crate::*;
use std::any::TypeId;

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
}

/// Names a field's type for the reference.
pub type TypeNamer<'a> = &'a dyn Fn(&Type) -> String;

/// Describes the plan fields of a spec struct from its tags: json (the
/// name), doc, default and enum (comma-separated; an entry "a=b" documents
/// a). type_name names a field's type for the reference; None uses
/// type_name. A field type_name calls "object" or "list of object" also
/// lists the fields of that object.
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
            type_: namer(&t),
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
            fd.fields = docs(&sub.fields(), namer, &format!("{}{sep}", fd.name), seen);
            seen.pop();
        }
        out.push(fd);
    }
    out
}

/// Returns the struct type a field of type t holds when the reference calls
/// it typ "object" or "list of object", with the separator its fields'
/// paths take ("." or "[]."); None otherwise.
fn object_of(t: &Type, typ: &str) -> Option<(Type, &'static str)> {
    let mut t = t.deref();
    let sep = match typ {
        "object" => ".",
        "list of object" => {
            if t.kind != TypeKind::Slice {
                return None;
            }
            t = t.elem()?.deref();
            "[]."
        }
        _ => return None,
    };
    if t.kind != TypeKind::Struct || t.custom || t.fields().is_empty() {
        return None;
    }
    Some((t, sep))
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
        TypeKind::Map | TypeKind::Struct => "object".to_string(),
        TypeKind::Any => "value".to_string(),
    }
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
        let names = |required: bool| -> Vec<&str> {
            op.fields
                .iter()
                .filter(|f| f.required == required)
                .map(|f| f.name.as_str())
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
        b += &format!("{:<width$}  {line}\n", op.name);
    }
    b += &format!(
        "\n`{}` gives one operation's fields, types and rules.\n",
        spell(tool, "help <op>")
    );
    b
}

/// The `help <op>` text.
pub fn op_help(op: &OpDoc) -> String {
    let mut b = format!("{}\n", op.name);
    if !op.summary.is_empty() {
        b += &format!("\n{}\n", gostd::strings::trim_space(&op.summary));
    }
    if !op.fields.is_empty() {
        b += "\nfields:\n";
    }
    for f in &op.fields {
        write_field_help(&mut b, f, "  ", 18);
    }
    if !op.rules.is_empty() {
        b += "\nrules:\n";
        for r in &op.rules {
            b += &format!("  {r}\n");
        }
    }
    b
}

/// Writes one field's line of `help <op>`, indented and padded to width,
/// then the fields of the object it holds, two spaces further in.
fn write_field_help(b: &mut String, f: &FieldDoc, indent: &str, width: usize) {
    let kind = if f.enum_.is_empty() {
        f.type_.clone()
    } else {
        f.enum_.join("|")
    };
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
    b.push('\n');
    for sub in &f.fields {
        write_field_help(
            b,
            sub,
            &format!("{indent}  "),
            width.saturating_sub(2).max(1),
        );
    }
}
