//! Writes the trait implementations, as source text.
use crate::parse::{Attrs, Body, Field, Item};
use std::fmt::Write;

const P: &str = "::cli";
const J: &str = "::gostd::json";

/// A json tag: the name and its options.
struct Json {
    name: String,
    omitempty: bool,
    omitzero: bool,
}

/// The json tag of a field; None without one.
fn json(a: &Attrs) -> Result<Option<Json>, String> {
    let Some(tag) = a.get("json")? else {
        return Ok(None);
    };
    let mut parts = tag.split(',');
    let name = parts.next().unwrap_or("").to_string();
    let mut j = Json {
        name,
        omitempty: false,
        omitzero: false,
    };
    for o in parts {
        match o {
            "omitempty" => j.omitempty = true,
            "omitzero" => j.omitzero = true,
            _ => return Err(format!("json option {o:?} is not supported")),
        }
    }
    Ok(Some(j))
}

/// Whether the field is an embedded Go struct, flattened.
fn embedded(f: &Field) -> bool {
    f.attrs.has("embed") && !f.attrs.has("json")
}

/// The strings of an enum's variants: tag json, else the variant's name.
fn names(vs: &[Field]) -> Result<Vec<String>, String> {
    vs.iter()
        .map(|v| Ok(json(&v.attrs)?.map_or(v.name.clone(), |j| j.name)))
        .collect()
}

/// `derive(Plan)`.
pub fn plan(it: &Item) -> Result<String, String> {
    if !it.lifetimes.is_empty() {
        return Err(format!("{}: a plan type owns its values", it.name));
    }
    match &it.body {
        Body::Struct(fs) => plan_struct(it, fs),
        Body::Newtype(f) => Ok(plan_newtype(it, f)),
        Body::Enum(vs) => plan_enum(it, vs),
    }
}

fn plan_struct(it: &Item, fs: &[Field]) -> Result<String, String> {
    let (mut list, mut arms, mut embeds, mut encode) =
        (String::new(), String::new(), String::new(), String::new());
    let (mut visit, mut visit_mut) = (String::new(), String::new());
    for f in fs {
        let (n, ty) = (&f.name, &f.ty);
        if embedded(f) {
            write!(list, "out.extend(<{ty} as {P}::PlanStruct>::fields());").unwrap();
            write!(embeds, "if {P}::PlanStruct::decode_field(&mut self.{n}, name, v, path, d) {{ return true; }}").unwrap();
            write!(visit, "{P}::PlanStruct::visit(&self.{n}, f);").unwrap();
            write!(visit_mut, "{P}::PlanStruct::visit_mut(&mut self.{n}, f);").unwrap();
            continue;
        }
        let Some(j) = json(&f.attrs)? else { continue };
        if j.name == "-" {
            continue;
        }
        let plan = f.attrs.get("plan")?.unwrap_or_default();
        let optional = plan == "optional" || f.attrs.has("default");
        let required = if f.attrs.flag("required") {
            "true".to_string()
        } else {
            format!("{} && <{ty} as {P}::PlanValue>::REQUIRED", !optional)
        };
        let mut tag = String::new();
        for p in &f.attrs.tag {
            let lit = if p.lit.is_empty() { "\"\"" } else { &p.lit };
            write!(tag, "({:?}, {lit}),", p.key).unwrap();
        }
        let field = format!(
            "{P}::Field {{ name: {:?}, required: {required}, needed: {}, tag: {P}::Tag(&[{tag}]), ty: <{ty} as {P}::PlanValue>::plan_type }}",
            j.name,
            plan == "needed"
        );
        write!(list, "out.push({field});").unwrap();
        write!(
            arms,
            "{:?} => {{ d.value(v, path, &mut self.{n}); return true; }}",
            j.name
        )
        .unwrap();
        write!(
            encode,
            "{P}::Encoded::member(&mut out, {:?}, {}, {P}::PlanValue::encode_value(&self.{n}));",
            j.name, j.omitzero
        )
        .unwrap();
        write!(visit, "f(&{field}, &self.{n});").unwrap();
        write!(visit_mut, "f(&{field}, &mut self.{n});").unwrap();
    }
    let name = &it.name;
    let mut out = format!(
        "#[automatically_derived] #[allow(unused_mut, unused_variables, clippy::all)]
        impl {P}::PlanStruct for {name} {{
            fn fields() -> ::std::vec::Vec<{P}::Field> {{ let mut out = ::std::vec::Vec::new(); {list} out }}
            fn plan_fields(&self) -> ::std::vec::Vec<{P}::Field> {{ <{name} as {P}::PlanStruct>::fields() }}
            fn plan_type_id(&self) -> ::std::any::TypeId {{ ::std::any::TypeId::of::<{name}>() }}
            fn decode_field(&mut self, name: &str, v: &{P}::Value, path: &str, d: &mut {P}::Decoder) -> bool {{
                match name {{ {arms} _ => {{}} }}
                {embeds}
                false
            }}
            fn visit(&self, f: &mut dyn FnMut(&{P}::Field, &dyn ::std::any::Any)) {{ {visit} }}
            fn visit_mut(&mut self, f: &mut dyn FnMut(&{P}::Field, &mut dyn ::std::any::Any)) {{ {visit_mut} }}
            fn encode_struct(&self) -> {P}::Encoded {{ let mut out = ::std::vec::Vec::new(); {encode} {P}::Encoded::Object(out) }}
        }}"
    );
    out += &plan_value(
        name,
        "",
        &format!("<{name} as ::std::default::Default>::default()"),
        &format!("{P}::Type::structure::<{name}>()"),
        "d.struct_(v, path, self, &[]);",
        &format!("{P}::PlanStruct::encode_struct(self)"),
    );
    Ok(out)
}

/// The `PlanValue` of a derived type, which prefers the type's own
/// `decode_plan`, `help_type`, `help_object` and `encode_plan`: inherent methods win over
/// those of `cli::hooks::Hooks`.
fn plan_value(
    name: &str,
    required: &str,
    zero: &str,
    ty: &str,
    decode: &str,
    encode: &str,
) -> String {
    format!(
        "#[automatically_derived] #[allow(unused_mut, unused_variables, clippy::all)]
        impl {P}::PlanValue for {name} {{
            {required}
            fn zero() -> Self {{ {zero} }}
            fn plan_type() -> {P}::Type {{
                use {P}::hooks::Hooks as _;
                let mut zero: {name} = {zero};
                {P}::Type::hooked(
                    {ty},
                    {P}::hooks::custom(|s: &mut {name}, v: &{P}::Value, p: &str, d: &mut {P}::Decoder| (*s).decode_plan(v.into(), p, d)),
                    zero.help_type().into(),
                    || {{
                        let mut zero: {name} = {zero};
                        zero.help_object().into()
                    }},
                )
            }}
            fn decode_value(&mut self, v: &{P}::Value, path: &str, d: &mut {P}::Decoder) {{
                use {P}::hooks::Hooks as _;
                if {P}::hooks::done((*self).decode_plan(v.into(), path, d)) {{ return; }}
                {decode}
            }}
            fn encode_value(&self) -> {P}::Encoded {{
                use {P}::hooks::Hooks as _;
                let own: ::std::option::Option<{P}::Encoded> = (*self).encode_plan().into();
                match own {{ ::std::option::Option::Some(e) => e, _ => {{ {encode} }} }}
            }}
        }}"
    )
}

fn plan_newtype(it: &Item, f: &Field) -> String {
    let (name, ty) = (&it.name, &f.ty);
    let mut out = plan_value(
        name,
        &format!("const REQUIRED: bool = <{ty} as {P}::PlanValue>::REQUIRED;"),
        &format!("{name}(<{ty} as {P}::PlanValue>::zero())"),
        &format!("{P}::Type::named::<{name}>(<{ty} as {P}::PlanValue>::plan_type())"),
        &format!("{P}::PlanValue::decode_value(&mut self.0, v, path, d);"),
        &format!("{P}::PlanValue::encode_value(&self.0)"),
    );
    if ty == "String" {
        // For decode_enum.
        write!(out, "#[automatically_derived] impl ::std::convert::From<&str> for {name} {{ fn from(s: &str) -> Self {{ {name}(s.into()) }} }}").unwrap();
    }
    out
}

fn plan_enum(it: &Item, vs: &[Field]) -> Result<String, String> {
    let name = &it.name;
    let names = names(vs)?;
    let (mut decode, mut encode) = (String::new(), String::new());
    for (v, s) in vs.iter().zip(&names) {
        write!(decode, "{s:?} => {name}::{},", v.name).unwrap();
        write!(encode, "{name}::{} => {s:?},", v.name).unwrap();
    }
    Ok(plan_value(
        name,
        "",
        &format!("<{name} as ::std::default::Default>::default()"),
        &format!("{P}::Type::named::<{name}>(<::std::string::String as {P}::PlanValue>::plan_type())"),
        &format!(
            "let mut s = ::std::string::String::new();
            if {P}::decode_enum(d, v, path, &{names:?}, &mut s) {{ *self = match s.as_str() {{ {decode} _ => return }}; }}"
        ),
        &format!("{P}::Encoded::String(match self {{ {encode} }}.into())"),
    ))
}

/// `derive(ToJson)`.
pub fn to_json(it: &Item) -> Result<String, String> {
    let (name, g) = (&it.name, &it.lifetimes);
    match &it.body {
        Body::Struct(fs) => {
            let (mut write_, mut zero) = (String::new(), String::from("true"));
            for f in fs {
                let n = &f.name;
                if embedded(f) {
                    write!(write_, "{J}::JsonFields::json_fields(&self.{n}, o);").unwrap();
                    continue;
                }
                let go = f.attrs.get("go")?;
                let (key, j) = match (json(&f.attrs)?, go) {
                    (Some(j), _) if j.name == "-" => continue,
                    (Some(j), Some(go)) if j.name.is_empty() => (go, j),
                    (Some(j), None) if j.name.is_empty() => {
                        return Err(format!(
                            "{n}: a json tag without a name needs go = \"FieldName\""
                        ));
                    }
                    (Some(j), _) => (j.name.clone(), j),
                    (None, Some(go)) => (
                        go,
                        Json {
                            name: String::new(),
                            omitempty: false,
                            omitzero: false,
                        },
                    ),
                    (None, None) => continue,
                };
                let mut cond = String::new();
                if j.omitempty {
                    write!(cond, "if !{J}::ToJson::is_empty(&self.{n})").unwrap();
                }
                if j.omitzero {
                    write!(cond, "if !{J}::ToJson::is_zero(&self.{n})").unwrap();
                }
                write!(write_, "{cond} {{ o.field({key:?}, &self.{n}); }}").unwrap();
                write!(zero, " && {J}::ToJson::is_zero(&self.{n})").unwrap();
            }
            Ok(format!(
                "#[automatically_derived] #[allow(unused_variables, clippy::all)]
                impl{g} {J}::JsonFields for {name}{g} {{
                    fn json_fields(&self, o: &mut {J}::ObjectWriter<'_>) {{ {write_} }}
                }}
                #[automatically_derived] #[allow(clippy::all)]
                impl{g} {J}::ToJson for {name}{g} {{
                    fn to_json(&self, e: &mut {J}::Encoder) {{ e.object(|o| {J}::JsonFields::json_fields(self, o)) }}
                    fn is_zero(&self) -> bool {{ {zero} }}
                }}"
            ))
        }
        Body::Newtype(_) => Ok(format!(
            "#[automatically_derived]
            impl{g} {J}::ToJson for {name}{g} {{
                fn to_json(&self, e: &mut {J}::Encoder) {{ {J}::ToJson::to_json(&self.0, e) }}
                fn is_empty(&self) -> bool {{ {J}::ToJson::is_empty(&self.0) }}
                fn is_zero(&self) -> bool {{ {J}::ToJson::is_zero(&self.0) }}
            }}"
        )),
        Body::Enum(vs) => {
            let mut arms = String::new();
            for (v, s) in vs.iter().zip(names(vs)?) {
                write!(arms, "{name}::{} => {s:?},", v.name).unwrap();
            }
            Ok(format!(
                "#[automatically_derived]
                impl{g} {J}::ToJson for {name}{g} {{
                    fn to_json(&self, e: &mut {J}::Encoder) {{ e.string(match self {{ {arms} }}) }}
                }}"
            ))
        }
    }
}
