//! What the decoder and the help know of plan types: the traits
//! `#[derive(Plan)]` implements, in place of Go's `reflect`.
use crate::*;
use gostd::json::{self, RawMessage};
use std::any::{Any, TypeId};
use std::collections::{BTreeMap, HashMap};
use std::hash::BuildHasher;
use std::rc::Rc;

/// The kinds of plan types (`reflect.Kind`, integers and floats merged).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeKind {
    Pointer,
    String,
    Bool,
    Int,
    Float,
    Slice,
    Array,
    Map,
    Struct,
    Any,
}

/// A plan type (`reflect.Type`), compared by identity.
#[derive(Clone)]
pub struct Type {
    /// The Rust type's identity.
    pub id: TypeId,
    /// The kind.
    pub kind: TypeKind,
    /// The length of an array.
    pub len: usize,
    /// Whether the type has its own `decode_plan` (a `PlanDecoder`).
    pub custom: bool,
    /// Its own help type (`HelpTyper`).
    pub help: Option<String>,
    /// The object it holds, as its own `help_object` describes it.
    pub object: fn() -> Option<ObjectHelp>,
    name: &'static str,
    elem: Option<fn() -> Type>,
    fields: fn() -> Vec<Field>,
}

impl PartialEq for Type {
    fn eq(&self, other: &Type) -> bool {
        self.id == other.id
    }
}

/// The name of `T` without its path and parameters.
fn short_name<T: ?Sized>() -> &'static str {
    let s = std::any::type_name::<T>();
    let s = &s[..s.find('<').unwrap_or(s.len())];
    s.rsplit("::").next().unwrap_or(s)
}

impl Type {
    /// The type of a plan value.
    pub fn of<T: PlanValue>() -> Type {
        T::plan_type()
    }
    /// A type of `kind` without parts.
    pub fn plain<T: 'static>(kind: TypeKind) -> Type {
        Type {
            id: TypeId::of::<T>(),
            kind,
            len: 0,
            custom: false,
            help: None,
            object: || None,
            name: short_name::<T>(),
            elem: None,
            fields: Vec::new,
        }
    }
    /// A pointer, list, map, or optional field of `elem`.
    pub fn with_elem<T: 'static>(kind: TypeKind, elem: fn() -> Type) -> Type {
        Type {
            elem: Some(elem),
            ..Type::plain::<T>(kind)
        }
    }
    /// The type with what `#[derive(Plan)]` found of its own.
    pub fn hooked(
        self,
        custom: bool,
        help: Option<String>,
        object: fn() -> Option<ObjectHelp>,
    ) -> Type {
        Type {
            custom: custom || self.custom,
            help: help.or(self.help),
            object,
            ..self
        }
    }
    /// A struct with plan fields.
    pub fn structure<T: PlanStruct>() -> Type {
        Type {
            fields: T::fields,
            ..Type::plain::<T>(TypeKind::Struct)
        }
    }
    /// The newtype `T` of the type `inner`.
    pub fn named<T: 'static>(inner: Type) -> Type {
        Type {
            id: TypeId::of::<T>(),
            name: short_name::<T>(),
            ..inner
        }
    }
    /// Whether it is `T`.
    pub fn is<T: 'static>(&self) -> bool {
        self.id == TypeId::of::<T>()
    }
    /// The type's name without its path ("ParagraphAddress").
    pub fn name(&self) -> &'static str {
        self.name
    }
    /// The type a pointer, list, map or optional field holds.
    pub fn elem(&self) -> Option<Type> {
        self.elem.map(|f| f())
    }
    /// The type under its pointers.
    pub fn deref(&self) -> Type {
        let mut t = self.clone();
        while t.kind == TypeKind::Pointer {
            match t.elem() {
                Some(e) => t = e,
                None => break,
            }
        }
        t
    }
    /// The type under its pointers and its optional fields (Opt).
    pub fn held(&self) -> Type {
        let mut t = self.clone();
        while matches!(t.kind, TypeKind::Pointer | TypeKind::Struct)
            && let Some(e) = t.elem()
        {
            t = e;
        }
        t
    }
    /// The plan fields of a struct (`cli.Fields`).
    pub fn fields(&self) -> Vec<Field> {
        (self.fields)()
    }
}

/// A Go struct tag: its keys and values.
#[derive(Clone, Copy, Debug)]
pub struct Tag(pub &'static [(&'static str, &'static str)]);

impl Tag {
    /// The value of `key`, if the tag has it.
    pub fn lookup(&self, key: &str) -> Option<&'static str> {
        self.0.iter().find(|p| p.0 == key).map(|p| p.1)
    }
    /// The value of `key`, "" without it.
    pub fn get(&self, key: &str) -> &'static str {
        self.lookup(key).unwrap_or("")
    }
}

/// Describes one plan field of a struct.
#[derive(Clone)]
pub struct Field {
    /// The wire name.
    pub name: &'static str,
    /// Required fields must be written: every field that is not a pointer
    /// (`Option`), an `Optional`, or tagged `plan = "optional"`.
    pub required: bool,
    /// Marks a field (`plan = "needed"`) that the decoder takes as optional
    /// but a rule of the operation requires: the reference lists it as
    /// required, and the rule's error names it.
    pub needed: bool,
    /// The struct tag, for the doc, default and enum texts.
    pub tag: Tag,
    /// The field's type.
    pub ty: fn() -> Type,
}

/// A struct with plan fields: an operation's Spec, or an object in one.
/// Implemented by `#[derive(Plan)]` on a struct only. A format's `trait Spec` has it as
/// a supertrait, so `&mut dyn Spec` passes where one is wanted.
#[diagnostic::on_unimplemented(
    note = "add #[derive(cli::Plan)] to the struct; a `trait Spec` needs `: cli::PlanStruct`"
)]
pub trait PlanStruct: Any {
    /// The plan fields in declaration order, embedded structs flattened.
    fn fields() -> Vec<Field>
    where
        Self: Sized;
    /// `fields`, of a value.
    fn plan_fields(&self) -> Vec<Field>;
    /// The identity of the struct's type (`reflect.TypeOf`).
    fn plan_type_id(&self) -> TypeId;
    /// Decodes `v` into the field with the wire name `name`; false when
    /// there is none.
    fn decode_field(&mut self, name: &str, v: &Value, path: &str, d: &mut Decoder) -> bool;
    /// Calls `f` with each plan field and its value, to be downcast.
    fn visit(&self, f: &mut dyn FnMut(&Field, &dyn Any));
    /// Calls `f` with each plan field and its value, to be downcast and set.
    fn visit_mut(&mut self, f: &mut dyn FnMut(&Field, &mut dyn Any));
    /// The wire form of the struct (docx's `encodeStruct`).
    fn encode_struct(&self) -> Encoded;
}

/// A type a plan field can have. A type with its own wire form (Go's
/// `PlanDecoder`) derives `Plan` like any other and has an inherent
/// `fn decode_plan(&mut self, v: &Value, path: &str, d: &mut Decoder)`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a type a plan field can have",
    note = "add #[derive(cli::Plan)] to its struct, newtype or enum; for an Opt<T> use cli::optional!; see crates/godrive/README.md"
)]
pub trait PlanValue: Sized + 'static {
    /// Whether a field of the type must be written, absent a tag.
    const REQUIRED: bool = true;
    /// Go's zero value, to decode into.
    fn zero() -> Self;
    /// The type, for the help.
    fn plan_type() -> Type;
    /// Decodes `v`, which is not null. Called through [`Decoder::value`].
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder);
    /// The wire form (docx's `encodeValue`).
    fn encode_value(&self) -> Encoded {
        Encoded::Null
    }
}

/// How `#[derive(Plan)]` finds a type's own `decode_plan`, `help_type`,
/// `help_object` and `encode_plan`: inherent methods win over these of the same name.
#[doc(hidden)]
pub mod hooks {
    use super::*;

    /// What the fallback `decode_plan` returns.
    pub struct Fallback;

    /// The fallbacks, on every type.
    pub trait Hooks {
        /// Decodes nothing: the type has no decoder of its own.
        fn decode_plan(&mut self, _v: &Value, _path: &str, _d: &mut Decoder) -> Fallback {
            Fallback
        }
        /// No type word of the type's own.
        fn help_type(&self) -> Option<String> {
            None
        }
        /// No fields of the type's own.
        fn help_object(&self) -> Option<ObjectHelp> {
            None
        }
        /// No encoding of the type's own.
        fn encode_plan(&self) -> Option<Encoded> {
            None
        }
    }
    impl<T> Hooks for T {}

    /// What a `decode_plan` may return: whether the type has its own.
    #[diagnostic::on_unimplemented(message = "decode_plan of a plan type must return nothing")]
    pub trait Outcome {
        const CUSTOM: bool;
    }
    impl Outcome for () {
        const CUSTOM: bool = true;
    }
    impl Outcome for Fallback {
        const CUSTOM: bool = false;
    }
    /// Whether the outcome is of a type's own `decode_plan`.
    pub fn done<R: Outcome>(_: R) -> bool {
        R::CUSTOM
    }
    /// Whether `f` calls a type's own `decode_plan`; it is not called.
    pub fn custom<S, R: Outcome>(_: impl Fn(&mut S, &Value, &str, &mut Decoder) -> R) -> bool {
        R::CUSTOM
    }
}

/// `cli::optional!(Opt);` implements [`PlanValue`] for a generic struct
/// `Opt<T> { v: T, set: bool }` of the calling crate: a field type that
/// tells absent from zero. `set` is true only when the field was written.
#[macro_export]
macro_rules! optional {
    ($name:ident) => {
        impl<T: $crate::PlanValue> $crate::PlanValue for $name<T> {
            const REQUIRED: bool = false;
            fn zero() -> Self {
                $name {
                    v: T::zero(),
                    set: false,
                }
            }
            fn plan_type() -> $crate::Type {
                $crate::Type::with_elem::<Self>($crate::TypeKind::Struct, T::plan_type)
            }
            fn decode_value(&mut self, v: &$crate::Value, path: &str, d: &mut $crate::Decoder) {
                let n = d.errs().len();
                d.value(v, path, &mut self.v);
                if d.errs().len() == n {
                    self.set = true;
                }
            }
        }
    };
}

/// The wire form of a plan value, for a plan's canonical JSON (docx's
/// `value`). A struct leaves out members that are Null.
#[derive(Clone, PartialEq, Debug)]
pub enum Encoded {
    Null,
    Bool(bool),
    U64(u64),
    I64(i64),
    F64(f64),
    String(String),
    Array(Vec<Encoded>),
    Object(Vec<(String, Encoded)>),
}

impl Encoded {
    /// Appends a struct's member, as the derive does: not when it is Null,
    /// nor when `omitzero` and it is a zero value.
    pub fn member(out: &mut Vec<(String, Encoded)>, name: &str, omitzero: bool, v: Encoded) {
        let zero = match &v {
            Encoded::Null => return,
            Encoded::Bool(b) => !b,
            Encoded::U64(n) => *n == 0,
            Encoded::I64(n) => *n == 0,
            Encoded::F64(f) => *f == 0.0,
            Encoded::String(s) => s.is_empty(),
            Encoded::Array(a) => a.is_empty(),
            Encoded::Object(_) => false,
        };
        if !(omitzero && zero) {
            out.push((name.to_string(), v));
        }
    }
}

impl PlanValue for String {
    fn zero() -> Self {
        String::new()
    }
    fn plan_type() -> Type {
        Type::plain::<String>(TypeKind::String)
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        if d.want(v, path, Kind::String) {
            self.clone_from(&v.str);
        }
    }
    fn encode_value(&self) -> Encoded {
        Encoded::String(self.clone())
    }
}

impl PlanValue for bool {
    fn zero() -> Self {
        false
    }
    fn plan_type() -> Type {
        Type::plain::<bool>(TypeKind::Bool)
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        if d.want(v, path, Kind::Bool) {
            *self = v.bool;
        }
    }
    fn encode_value(&self) -> Encoded {
        Encoded::Bool(*self)
    }
}

macro_rules! ints {
    ($parse:ident, $from:literal: $($t:ty)*) => {$(
        impl PlanValue for $t {
            fn zero() -> Self {
                0
            }
            fn plan_type() -> Type {
                Type::plain::<$t>(TypeKind::Int)
            }
            fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
                if d.want(v, path, Kind::Number) {
                    match gostd::strconv::$parse(&v.num, 10, <$t>::BITS.into()) {
                        Ok(n) => *self = n as $t,
                        Err(_) => d.fail(
                            CODE_INVALID_PLAN,
                            path,
                            v,
                            format!(concat!("expected a whole number", $from, " that fits {} bits, found {}"), <$t>::BITS, v.num),
                        ),
                    }
                }
            }
            fn encode_value(&self) -> Encoded {
                encode_int(self)
            }
        }
    )*};
}
ints!(parse_int, "": i8 i16 i32 i64);
ints!(parse_uint, " from 0": u8 u16 u32 u64);

/// The wire form of an integer: docx's canonical JSON knows `uint64` only.
fn encode_int(n: &dyn Any) -> Encoded {
    n.downcast_ref::<u64>()
        .map_or(Encoded::Null, |n| Encoded::U64(*n))
}

/// Parses a number a float field takes.
pub(crate) fn number(v: &Value, path: &str, d: &mut Decoder) -> Option<f64> {
    match gostd::strconv::parse_float(&v.num, 64) {
        Ok(f) if !f.is_infinite() => Some(f),
        _ => {
            d.fail(
                CODE_INVALID_PLAN,
                path,
                v,
                format!("the number {} is out of range", v.num),
            );
            None
        }
    }
}

macro_rules! floats {
    ($($t:ty)*) => {$(
        impl PlanValue for $t {
            fn zero() -> Self {
                0.0
            }
            fn plan_type() -> Type {
                Type::plain::<$t>(TypeKind::Float)
            }
            fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
                if d.want(v, path, Kind::Number)
                    && let Some(f) = number(v, path, d)
                {
                    *self = f as $t;
                }
            }
            fn encode_value(&self) -> Encoded {
                Encoded::F64((*self).into())
            }
        }
    )*};
}
floats!(f32 f64);

/// Go's `*T`: nil until written.
impl<T: PlanValue> PlanValue for Option<T> {
    const REQUIRED: bool = false;
    fn zero() -> Self {
        None
    }
    fn plan_type() -> Type {
        Type::with_elem::<Self>(TypeKind::Pointer, T::plan_type)
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        let mut x = T::zero();
        d.value(v, path, &mut x);
        *self = Some(x);
    }
    fn encode_value(&self) -> Encoded {
        self.as_ref().map_or(Encoded::Null, T::encode_value)
    }
}

/// Go's `*T` that is never nil in a decoded plan.
impl<T: PlanValue> PlanValue for Rc<T> {
    const REQUIRED: bool = false;
    fn zero() -> Self {
        Rc::new(T::zero())
    }
    fn plan_type() -> Type {
        Type::with_elem::<Self>(TypeKind::Pointer, T::plan_type)
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        let mut x = T::zero();
        d.value(v, path, &mut x);
        *self = Rc::new(x);
    }
    fn encode_value(&self) -> Encoded {
        (**self).encode_value()
    }
}

impl<T: PlanValue> PlanValue for Vec<T> {
    fn zero() -> Self {
        Vec::new()
    }
    fn plan_type() -> Type {
        Type::with_elem::<Self>(TypeKind::Slice, T::plan_type)
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        if d.want(v, path, Kind::Array) {
            let mut out = Vec::with_capacity(v.items.len());
            for (i, it) in v.items.iter().enumerate() {
                let mut x = T::zero();
                d.value(it, &index(path, i as i64), &mut x);
                out.push(x);
            }
            *self = out;
        }
    }
    fn encode_value(&self) -> Encoded {
        Encoded::Array(self.iter().map(T::encode_value).collect())
    }
}

impl<T: PlanValue, const N: usize> PlanValue for [T; N] {
    fn zero() -> Self {
        std::array::from_fn(|_| T::zero())
    }
    fn plan_type() -> Type {
        Type {
            len: N,
            ..Type::with_elem::<Self>(TypeKind::Array, T::plan_type)
        }
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        if d.want(v, path, Kind::Array) {
            if v.items.len() != N {
                d.fail(
                    CODE_INVALID_PLAN,
                    path,
                    v,
                    format!("expected a list of {N}, found {}", v.items.len()),
                );
                return;
            }
            for (i, it) in v.items.iter().enumerate() {
                d.value(it, &index(path, i as i64), &mut self[i]);
            }
        }
    }
}

/// Decodes the members of an object as map entries.
fn entries<V: PlanValue>(v: &Value, path: &str, d: &mut Decoder, mut f: impl FnMut(String, V)) {
    for m in &v.members {
        let mut x = V::zero();
        d.value(&m.value, &join(path, &m.key), &mut x);
        f(m.key.clone(), x);
    }
}

impl<V: PlanValue> PlanValue for BTreeMap<String, V> {
    fn zero() -> Self {
        BTreeMap::new()
    }
    fn plan_type() -> Type {
        Type::with_elem::<Self>(TypeKind::Map, V::plan_type)
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        if d.want(v, path, Kind::Object) {
            self.clear();
            entries(v, path, d, |k, x| {
                self.insert(k, x);
            });
        }
    }
}

impl<V: PlanValue, S: BuildHasher + Default + 'static> PlanValue for HashMap<String, V, S> {
    fn zero() -> Self {
        HashMap::default()
    }
    fn plan_type() -> Type {
        Type::with_elem::<Self>(TypeKind::Map, V::plan_type)
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        if d.want(v, path, Kind::Object) {
            self.clear();
            entries(v, path, d, |k, x| {
                self.insert(k, x);
            });
        }
    }
}

/// The plan's text of the value, as written.
impl PlanValue for RawMessage {
    fn zero() -> Self {
        RawMessage::default()
    }
    fn plan_type() -> Type {
        Type::with_elem::<Self>(TypeKind::Slice, u8::plan_type)
    }
    fn decode_value(&mut self, v: &Value, _path: &str, d: &mut Decoder) {
        self.0 = d.text(v).to_vec();
    }
}

/// Go's `any`: Null is nil, for a field left out.
impl PlanValue for json::Value {
    fn zero() -> Self {
        json::Value::Null
    }
    fn plan_type() -> Type {
        Type::plain::<Self>(TypeKind::Any)
    }
    fn decode_value(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        if let Some(g) = d.generic(v, path) {
            *self = g;
        }
    }
}
