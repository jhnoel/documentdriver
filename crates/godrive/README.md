# Plan structs and JSON results in the port

Go's `internal/cli` read struct tags by reflection; here `#[derive(cli::Plan)]`
and `#[derive(cli::ToJson)]` do (`godrive::Plan`, `godrive::ToJson` are the
same). A field carries its Go tag verbatim, keys as in Go (`enum_` and
`default_` with an underscore):

```rust
#[tag(json = "rot,omitempty", plan = "optional", doc = "...", default_ = "0", enum_ = "a,b=c", chars = "xml")]
#[tag(embed)]          // an embedded struct without a json tag: flattened
#[tag(go = "Name")]    // ToJson only: an exported field without a json tag
```

A field without a json tag is not a plan field. A Go `*T` is `Option<T>`,
`any` is `gostd::json::Value` (`Value::Null` is nil), `json.RawMessage` is
`gostd::json::RawMessage`. Structs need `Default`.

**Every type used as a plan field needs `#[derive(cli::Plan)]`**: structs,
newtypes (`struct ParagraphAddress(pub String)`), and enums of unit variants
(`#[tag(json = "at_least")]` per variant, else the variant's name). The error
"is not a type a plan field can have" means it is missing.

A field is required unless it is an `Option`, an `Opt`, or tagged
`plan = "optional"` or `default_`. If you made a Go slice that is required an
`Option<Vec<T>>` (nil matters), add `#[plan(required)]`.

## docx: address newtypes, defaults, xml text

```rust
#[derive(Clone, Default, cli::Plan)]
pub struct TextReplace {
    #[tag(json = "at", default_ = "null")]
    pub at: Option<ParagraphTargets>,
    #[tag(json = "all,omitzero", default_ = "false", doc = "Replace every match within the scope.")]
    pub all: bool,
    #[tag(json = "with", chars = "xml")]
    pub with: String,
}
```

docx's `encodeStruct`/`encodeValue` (canonical.go) are `spec.encode_struct()`
and `PlanValue::encode_value`, giving a `cli::Encoded`. A type with a Go
`encodeJSON` has an inherent `fn encode_plan(&self) -> cli::Encoded`; the
derive finds it. Integers other than `u64` encode as Null, as in Go. These
bytes seed ids: check them against Go.

## vsdx: a type with its own wire form (PlanDecoder, HelpTyper)

Give it an **inherent** `decode_plan` (and `help_type`) and derive `Plan`; the
derive calls it instead of the generic decoder. There is no trait to
implement. Take `v: &cli::Value`; `Option<&cli::Value>` also works.

```rust
#[derive(Clone, Default, cli::Plan)]
pub struct PaintSpec { pub none: bool, pub hex: String }

impl PaintSpec {
    pub fn help_type(&self) -> String { "object|\"none\"".into() }
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        match v.kind {
            cli::Kind::String if v.str == "none" => self.none = true,
            cli::Kind::Object => if let Some(h) = v.get("hex") {
                d.value(h, &cli::join(path, "hex"), &mut self.hex);
            },
            _ => d.fail(cli::CODE_INVALID_PLAN, path, v, format!("expected a string or an object, found {}", v.kind)),
        }
    }
}
```

A type help calls an object lists its fields with an inherent
`fn help_object(&self) -> cli::ObjectHelp`: the name of its kind, which the
SDKs give its type, its fields (`cli::field_docs` of a struct with its wire
form, or `cli::field_doc` one by one), and its `forms` when only some sets of
them go together. `test_objects` in `crates/sdkgen` compares them with what
`decode_plan` reads.

Go's `HelpType` on a **pointer** receiver (pptx `InsetsSpec`) is never
consulted: do not port it as `help_type`, delete it.

## xlsx: enumerations

```rust
#[derive(Clone, Default, cli::Plan)]
pub struct Position(pub String);

impl Position {
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        cli::decode_enum(d, v, path, &["before", "after"], self);   // T: From<&str>, derived for newtypes of String
    }
}
```

## pptx: `Opt<T>`, embedded structs, object specs

```rust
#[derive(Clone, Default)]
pub struct Opt<T> { pub v: T, pub set: bool }
cli::optional!(Opt);                     // once; replaces Slot and MarkSet

#[derive(Clone, Default, cli::Plan)]
pub struct SetSpec {
    #[tag(json = "at")]
    pub at: String,
    #[tag(embed)]
    pub transform: Transform,            // its fields are SetSpec's
    #[tag(json = "fill")]
    pub fill: Option<FillSpec>,          // FillSpec has decode_plan
}
```

A nested object inside `decode_plan`: `d.struct_(v, path, &mut w, &[])`, `w`
any struct with the derive (it may be declared in the function).

## The operation table

`PlanStruct` is dyn-safe. Make it the supertrait of the format's spec trait:

```rust
pub trait Spec: cli::PlanStruct { fn run(&self, env: &Env) -> gostd::Result<()>; }

let mut spec: Box<dyn Spec> = (def.new)();
d.struct_(v, &path, &mut *spec, &["op"]);          // d.Struct(v, path, spec, "op")
cli::field_docs(&*spec, None);                     // cli.FieldDocs(reflect.TypeOf(..).Elem(), nil)
spec.plan_fields();                                // cli.Fields(reflect.TypeOf(..).Elem())
cli::OpIndex::new(&OPS, |d| d.name.into(), |d| (d.new)().plan_type_id()).of(&*spec);
```

A type namer is `&dyn Fn(&cli::Type) -> String`: `t.is::<CellAddress>()`,
`t.name()` ("ParagraphAddress"), `t.kind`, `t.elem()`, `t.deref()` (the type
under its pointers), then `cli::type_name(t)`.

Reflection over fields (`As`, alias resolution) is `visit`/`visit_mut`:

```rust
spec.visit_mut(&mut |f: &cli::Field, x: &mut dyn std::any::Any| {
    if let Some(a) = x.downcast_mut::<SheetAddress>() { /* f.name is the json name */ }
    if let Some(Some(a)) = x.downcast_mut::<Option<SheetAddress>>() { /* a set pointer */ }
});
```

## Errors

`cli.Errorf(cli.CodeX, path, "f %q", s)` is `cli::err!(cli::CODE_X, path, "f {}", q(s))`
(`gostd::fmt::q`), a `cli::Error`; `?` and `.into()` turn it into a
`gostd::Error` and back (`as_errors`). `.with_hint(..)`, `.with_detail(..)`.
`d.fail(code, path, v, message)` takes a `&Value`, `Some(&Value)` or `None`;
an `Rc<Value>` member is `&**v` there. `d.err()?` is `d.Err()`.

## JSON results

`cli::marshal(&x)` (no HTML escaping) and `gostd::json::marshal(&x)`
(`json.Marshal`) need `ToJson`; the derive also takes structs with lifetimes.
Go's `MarshalJSON` is a hand-written impl:

```rust
impl gostd::json::ToJson for KeyEntry {
    fn to_json(&self, e: &mut gostd::json::Encoder) {
        e.object(|o| { o.field("n", &self.n); o.field("id", &self.id); });   // or e.raw(bytes), e.fail(err)
    }
}
```

`Vec` is `[]` and never null: where Go marshals a nil slice as null and the
result shows it, use `Option<Vec<T>>`. With `omitempty` a plain `Vec` is right.
Reading: `json::parse` (`any`), `raw_array`, `raw_object`, `raw_members`
(text order), `parse_string`, `parse_f64`.
