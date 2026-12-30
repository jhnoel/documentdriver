//! Port of the parts of Go's `encoding/json` the program uses: marshalling
//! ([`ToJson`], derived with `#[derive(ToJson)]`), [`compact`], [`indent`],
//! and unmarshalling into a [`Value`] or into raw parts.
use crate::errors::{self, Error, Result};
use crate::strings::bytes::each_special;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::ops::Deref;
use std::rc::Rc;

pub use godrive::ToJson;

/// A type `encoding/json` can marshal.
pub trait ToJson {
    /// Writes the value.
    fn to_json(&self, e: &mut Encoder);
    /// Whether `omitempty` leaves it out: false, 0, "", None, an empty list
    /// or map; never a struct.
    fn is_empty(&self) -> bool {
        false
    }
    /// Whether `omitzero` leaves it out: Go's zero value.
    fn is_zero(&self) -> bool {
        self.is_empty()
    }
    /// `is_empty` of an `Rc` of it: false (a pointer that is not nil)
    /// except for `Rc<str>` and `Rc<[T]>`, which stand for values.
    #[doc(hidden)]
    fn rc_is_empty(&self) -> bool {
        false
    }
}

/// The members of a struct, for the object it is embedded in. Derived.
pub trait JsonFields {
    /// Writes the members.
    fn json_fields(&self, o: &mut ObjectWriter<'_>);
}

/// A JSON encoder writing to its buffer, compactly. The first failure is
/// kept and reported by [`Encoder::finish`].
pub struct Encoder {
    buf: Vec<u8>,
    escape_html: bool,
    err: Option<Error>,
}

impl Encoder {
    /// An encoder; `escape_html` is Go's `SetEscapeHTML` (its default true).
    pub fn new(escape_html: bool) -> Encoder {
        Encoder {
            buf: Vec::new(),
            escape_html,
            err: None,
        }
    }
    /// The JSON, or the first failure.
    pub fn finish(self) -> Result<Vec<u8>> {
        match self.err {
            Some(e) => Err(e),
            None => Ok(self.buf),
        }
    }
    /// Records a failure (a `MarshalJSON` that returns an error).
    pub fn fail(&mut self, err: Error) {
        self.err.get_or_insert(err);
    }
    /// Writes a string.
    pub fn string(&mut self, s: &str) {
        self.buf.push(b'"');
        self.escaped(crate::os::shown(s).as_bytes(), true);
        self.buf.push(b'"');
    }
    /// Writes string content: with `all`, every escape a string needs; else
    /// only what an already quoted string still gets.
    fn escaped(&mut self, b: &[u8], all: bool) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let html = self.escape_html;
        let special = |c: u8| {
            c == 0xE2
                || html && matches!(c, b'<' | b'>' | b'&')
                || all && (c < 0x20 || matches!(c, b'"' | b'\\'))
        };
        self.buf.reserve(b.len() + 2);
        let mut start = 0;
        each_special(b, special, |i, c| {
            let mut n = 1;
            let short: &[u8] = match c {
                0xE2 if matches!(b.get(i + 1..i + 3), Some([0x80, 0xA8 | 0xA9])) => {
                    n = 3;
                    b""
                }
                0xE2 => return,
                b'"' => b"\\\"",
                b'\\' => b"\\\\",
                0x08 => b"\\b",
                0x0c => b"\\f",
                b'\n' => b"\\n",
                b'\r' => b"\\r",
                b'\t' => b"\\t",
                _ => b"",
            };
            self.buf.extend_from_slice(&b[start..i]);
            if !short.is_empty() {
                self.buf.extend_from_slice(short);
            } else if n == 3 {
                self.buf.extend_from_slice(b"\\u202");
                self.buf.push(HEX[(b[i + 2] & 0xf) as usize]);
            } else {
                self.buf.extend_from_slice(b"\\u00");
                self.buf.push(HEX[(c >> 4) as usize]);
                self.buf.push(HEX[(c & 0xf) as usize]);
            }
            start = i + n;
        });
        self.buf.extend_from_slice(&b[start..]);
    }
    /// Writes JSON text, checked and compacted as Go does with the result
    /// of a `MarshalJSON`.
    pub fn raw(&mut self, text: &[u8]) {
        let r = scan(text, "value", &mut |t| match t {
            Token::Str(s) => self.escaped(s, false),
            Token::Lit(s) => self.buf.extend_from_slice(s),
            Token::Open(c) | Token::Close(c) => self.buf.push(c),
            Token::Comma => self.buf.push(b','),
            Token::Colon => self.buf.push(b':'),
        });
        if let Err(e) = r {
            self.fail(crate::errorf!(wrap e; "json: error calling MarshalJSON for type *jsontext.Value: {e}"));
        }
    }
    /// Writes an ASCII literal (a number, true, null) unchecked.
    pub fn literal(&mut self, s: &str) {
        self.buf.extend_from_slice(s.as_bytes());
    }
    /// Writes an object whose members `f` writes.
    pub fn object(&mut self, f: impl FnOnce(&mut ObjectWriter<'_>)) {
        self.buf.push(b'{');
        f(&mut ObjectWriter {
            e: self,
            first: true,
        });
        self.buf.push(b'}');
    }
    /// Writes a list.
    pub fn list<T: ToJson>(&mut self, items: impl IntoIterator<Item = T>) {
        self.buf.push(b'[');
        for (i, x) in items.into_iter().enumerate() {
            if i > 0 {
                self.buf.push(b',');
            }
            x.to_json(self);
        }
        self.buf.push(b']');
    }
}

/// Writes the members of an object in order.
pub struct ObjectWriter<'a> {
    e: &'a mut Encoder,
    first: bool,
}

impl ObjectWriter<'_> {
    /// Writes one member.
    pub fn field<T: ToJson + ?Sized>(&mut self, key: &str, v: &T) {
        if !self.first {
            self.e.buf.push(b',');
        }
        self.first = false;
        self.e.string(key);
        self.e.buf.push(b':');
        v.to_json(self.e);
    }
}

/// `json.Marshal`: HTML characters are escaped.
pub fn marshal<T: ToJson + ?Sized>(v: &T) -> Result<Vec<u8>> {
    marshal_with(v, true)
}

/// Marshals with `SetEscapeHTML(escape_html)`, without the newline an
/// `Encoder` adds.
pub fn marshal_with<T: ToJson + ?Sized>(v: &T, escape_html: bool) -> Result<Vec<u8>> {
    let mut e = Encoder::new(escape_html);
    v.to_json(&mut e);
    e.finish()
}

/// [`marshal`].
pub fn to_vec<T: ToJson + ?Sized>(v: &T) -> Result<Vec<u8>> {
    marshal(v)
}

/// [`marshal`] as a string.
pub fn to_string<T: ToJson + ?Sized>(v: &T) -> Result<String> {
    marshal(v).map(text)
}

/// JSON this module wrote, as a string.
fn text(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

macro_rules! ints {
    ($($t:ty)*) => {$(
        impl ToJson for $t {
            fn to_json(&self, e: &mut Encoder) {
                e.literal(&self.to_string());
            }
            fn is_empty(&self) -> bool {
                *self == 0
            }
        }
        impl JsonKey for $t {
            fn json_key(&self) -> Cow<'_, str> {
                Cow::Owned(self.to_string())
            }
        }
    )*};
}
ints!(i8 i16 i32 i64 isize u8 u16 u32 u64 usize);

macro_rules! floats {
    ($($t:ty, $bits:literal;)*) => {$(
        impl ToJson for $t {
            fn to_json(&self, e: &mut Encoder) {
                let x = *self;
                if !x.is_finite() {
                    let name = if x.is_nan() { "NaN" } else if x > 0.0 { "+Inf" } else { "-Inf" };
                    e.fail(crate::errorf!("json: unsupported value: {name}"));
                    return;
                }
                let abs = x.abs();
                let mut s = String::new();
                // strconv's digits, not std's: of two shortest texts that are
                // equally near, Go writes the even one.
                if abs != 0.0 && !(1e-6..1e21).contains(&abs) {
                    crate::strconv::float_text(&mut s, x.into(), 'e', -1, $bits);
                    // e-09 is written e-9.
                    s = s.replace("e-0", "e-");
                } else {
                    crate::strconv::float_text(&mut s, x.into(), 'f', -1, $bits);
                }
                e.literal(&s);
            }
            fn is_empty(&self) -> bool {
                *self == 0.0
            }
            fn is_zero(&self) -> bool {
                *self == 0.0 && self.is_sign_positive()
            }
        }
    )*};
}
floats!(f32, 32; f64, 64;);

impl ToJson for bool {
    fn to_json(&self, e: &mut Encoder) {
        e.literal(if *self { "true" } else { "false" });
    }
    fn is_empty(&self) -> bool {
        !*self
    }
}

impl ToJson for str {
    fn to_json(&self, e: &mut Encoder) {
        e.string(self);
    }
    fn is_empty(&self) -> bool {
        str::is_empty(self)
    }
    fn rc_is_empty(&self) -> bool {
        str::is_empty(self)
    }
}

impl ToJson for String {
    fn to_json(&self, e: &mut Encoder) {
        e.string(self);
    }
    fn is_empty(&self) -> bool {
        String::is_empty(self)
    }
}

impl<T: ToJson + ToOwned + ?Sized> ToJson for Cow<'_, T> {
    fn to_json(&self, e: &mut Encoder) {
        (**self).to_json(e);
    }
    fn is_empty(&self) -> bool {
        (**self).is_empty()
    }
    fn is_zero(&self) -> bool {
        (**self).is_zero()
    }
}

/// A borrow is transparent.
impl<T: ToJson + ?Sized> ToJson for &T {
    fn to_json(&self, e: &mut Encoder) {
        (**self).to_json(e);
    }
    fn is_empty(&self) -> bool {
        (**self).is_empty()
    }
    fn is_zero(&self) -> bool {
        (**self).is_zero()
    }
}

/// A pointer that is not nil: never empty (but see `rc_is_empty`).
impl<T: ToJson + ?Sized> ToJson for Rc<T> {
    fn to_json(&self, e: &mut Encoder) {
        (**self).to_json(e);
    }
    fn is_empty(&self) -> bool {
        (**self).rc_is_empty()
    }
}

/// As `Rc`.
impl<T: ToJson + ?Sized> ToJson for Box<T> {
    fn to_json(&self, e: &mut Encoder) {
        (**self).to_json(e);
    }
    fn is_empty(&self) -> bool {
        (**self).rc_is_empty()
    }
}

/// None is null, and is what `omitempty` and `omitzero` leave out.
impl<T: ToJson> ToJson for Option<T> {
    fn to_json(&self, e: &mut Encoder) {
        match self {
            Some(x) => x.to_json(e),
            None => e.literal("null"),
        }
    }
    fn is_empty(&self) -> bool {
        self.is_none()
    }
}

impl<T: ToJson> ToJson for [T] {
    fn to_json(&self, e: &mut Encoder) {
        e.list(self);
    }
    fn is_empty(&self) -> bool {
        <[T]>::is_empty(self)
    }
    fn rc_is_empty(&self) -> bool {
        <[T]>::is_empty(self)
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self, e: &mut Encoder) {
        e.list(self);
    }
    fn is_empty(&self) -> bool {
        Vec::is_empty(self)
    }
}

impl<T: ToJson, const N: usize> ToJson for [T; N] {
    fn to_json(&self, e: &mut Encoder) {
        e.list(self);
    }
    fn is_empty(&self) -> bool {
        N == 0
    }
    fn is_zero(&self) -> bool {
        self.iter().all(ToJson::is_zero)
    }
}

/// A map key: the text Go writes for it.
pub trait JsonKey {
    /// The key's text.
    fn json_key(&self) -> Cow<'_, str>;
}

impl JsonKey for String {
    fn json_key(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}
impl JsonKey for &str {
    fn json_key(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}
impl JsonKey for Cow<'_, str> {
    fn json_key(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}
impl JsonKey for Rc<str> {
    fn json_key(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}

/// Writes map entries sorted by the text of their keys.
fn write_map<'a, K: JsonKey + 'a, V: ToJson + 'a>(
    e: &mut Encoder,
    it: impl Iterator<Item = (&'a K, &'a V)>,
) {
    let mut es: Vec<_> = it.map(|(k, v)| (k.json_key(), v)).collect();
    es.sort_by(|a, b| a.0.cmp(&b.0));
    e.object(|o| es.iter().for_each(|(k, v)| o.field(k, *v)));
}

impl<K: JsonKey, V: ToJson> ToJson for BTreeMap<K, V> {
    fn to_json(&self, e: &mut Encoder) {
        write_map(e, self.iter());
    }
    fn is_empty(&self) -> bool {
        BTreeMap::is_empty(self)
    }
}

impl<K: JsonKey, V: ToJson, S> ToJson for HashMap<K, V, S> {
    fn to_json(&self, e: &mut Encoder) {
        write_map(e, self.iter());
    }
    fn is_empty(&self) -> bool {
        HashMap::is_empty(self)
    }
}

impl<T: JsonFields> JsonFields for Option<T> {
    fn json_fields(&self, o: &mut ObjectWriter<'_>) {
        if let Some(x) = self {
            x.json_fields(o);
        }
    }
}

impl<T: JsonFields + ?Sized> JsonFields for Rc<T> {
    fn json_fields(&self, o: &mut ObjectWriter<'_>) {
        (**self).json_fields(o);
    }
}

/// `json.RawMessage`: JSON text, marshalled as it is (checked, compacted).
/// Empty is Go's nil: null, and left out by `omitempty`.
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct RawMessage(pub Vec<u8>);

impl RawMessage {
    /// The text.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("")
    }
}

impl Deref for RawMessage {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.0
    }
}
impl From<Vec<u8>> for RawMessage {
    fn from(b: Vec<u8>) -> RawMessage {
        RawMessage(b)
    }
}
impl From<String> for RawMessage {
    fn from(s: String) -> RawMessage {
        RawMessage(s.into_bytes())
    }
}
impl From<&str> for RawMessage {
    fn from(s: &str) -> RawMessage {
        RawMessage(s.as_bytes().to_vec())
    }
}

impl ToJson for RawMessage {
    fn to_json(&self, e: &mut Encoder) {
        if self.0.is_empty() {
            e.literal("null");
        } else {
            e.raw(&self.0);
        }
    }
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// `json.Number`: a number's text. Empty is written 0, and left out by
/// `omitempty`.
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Number(pub String);

impl Deref for Number {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl std::fmt::Display for Number {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl From<String> for Number {
    fn from(s: String) -> Number {
        Number(s)
    }
}
impl From<&str> for Number {
    fn from(s: &str) -> Number {
        Number(s.to_string())
    }
}

/// The length of the JSON number `b` starts with, or where a digit it needs
/// is missing.
fn number_len(b: &[u8]) -> std::result::Result<usize, usize> {
    let digits = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let start = (b.first() == Some(&b'-')) as usize;
    let mut i = match b.get(start) {
        Some(b'0') => start + 1,
        Some(b'1'..=b'9') => digits(start),
        _ => return Err(start),
    };
    if b.get(i) == Some(&b'.') {
        let j = digits(i + 1);
        if j == i + 1 {
            return Err(j);
        }
        i = j;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let from = i + 1 + matches!(b.get(i + 1), Some(b'+' | b'-')) as usize;
        let j = digits(from);
        if j == from {
            return Err(j);
        }
        i = j;
    }
    Ok(i)
}

impl ToJson for Number {
    fn to_json(&self, e: &mut Encoder) {
        if self.0.is_empty() {
            e.literal("0");
        } else if number_len(self.0.as_bytes()) == Ok(self.0.len()) {
            e.literal(&self.0);
        } else {
            e.fail(crate::errorf!(
                "json: error calling MarshalJSONTo for type *json.Number: cannot parse {:?} as JSON number: invalid syntax",
                self.0
            ));
        }
    }
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Go's `any` holding JSON: nil, bool, float64 (or an integer or a
/// `json.Number`), string, `[]any`, `map[string]any`, or raw JSON. A
/// [`parse`]d number is a `Float`.
#[derive(Clone, Default, PartialEq, Debug)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
    Raw(RawMessage),
}

impl Value {
    /// The string, for a `String`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }
    /// The boolean, for a `Bool`.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
    /// The number, for a `Float`.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }
    /// The integer, for an `Int`.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }
    /// The items, for an `Array`.
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }
    /// The members, for an `Object`.
    pub fn as_object(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Object(m) => Some(m),
            _ => None,
        }
    }
    /// The member named `key`, for an `Object` that has it.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_object()?.get(key)
    }
}

/// `omitempty` and `omitzero` leave out a nil interface only.
impl ToJson for Value {
    fn to_json(&self, e: &mut Encoder) {
        match self {
            Value::Null => e.literal("null"),
            Value::Bool(b) => b.to_json(e),
            Value::Int(i) => i.to_json(e),
            Value::Float(f) => f.to_json(e),
            Value::Number(n) => n.to_json(e),
            Value::String(s) => e.string(s),
            Value::Array(a) => a.to_json(e),
            Value::Object(m) => m.to_json(e),
            Value::Raw(r) => r.to_json(e),
        }
    }
    fn is_empty(&self) -> bool {
        matches!(self, Value::Null)
    }
}

macro_rules! value_from {
    ($($t:ty => |$x:ident| $e:expr;)*) => {$(
        impl From<$t> for Value {
            fn from($x: $t) -> Value {
                $e
            }
        }
    )*};
}
value_from! {
    bool => |x| Value::Bool(x);
    i64 => |x| Value::Int(x);
    i32 => |x| Value::Int(x.into());
    u32 => |x| Value::Int(x.into());
    f64 => |x| Value::Float(x);
    Number => |x| Value::Number(x);
    String => |x| Value::String(x);
    &str => |x| Value::String(x.to_string());
    Cow<'_, str> => |x| Value::String(x.into_owned());
    RawMessage => |x| Value::Raw(x);
    BTreeMap<String, Value> => |x| Value::Object(x);
}
impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(x: Vec<T>) -> Value {
        Value::Array(x.into_iter().map(Into::into).collect())
    }
}

/// One token of a JSON text; strings keep their quotes.
enum Token<'a> {
    Open(u8),
    Close(u8),
    Comma,
    Colon,
    Str(&'a [u8]),
    Lit(&'a [u8]),
}

/// Go's nesting limit.
const MAX_DEPTH: usize = 10000;

/// Checks one JSON text and hands its tokens to `f`, without recursion.
/// `element` is Go's word for a list's entry in an error.
fn scan<'a>(b: &'a [u8], element: &str, f: &mut dyn FnMut(Token<'a>)) -> Result<()> {
    #[derive(PartialEq, Clone, Copy)]
    enum Want {
        Value,
        ValueOrClose,
        KeyOrClose,
        Key,
        Colon,
        After,
    }
    let end = || Err(errors::new("unexpected end of JSON input"));
    let bad = |i: usize, context: &str| {
        Err(errors::new(format!(
            "invalid character {} {context}",
            quote_char(b, i)
        )))
    };
    let mut stack: Vec<u8> = Vec::new();
    let mut want = Want::Value;
    let mut i = 0;
    loop {
        while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
            i += 1;
        }
        if i >= b.len() {
            return if want == Want::After && stack.is_empty() {
                Ok(())
            } else {
                end()
            };
        }
        let c = b[i];
        match want {
            Want::Key | Want::KeyOrClose
                if c != b'"' && !(c == b'}' && want == Want::KeyOrClose) =>
            {
                return bad(i, "looking for beginning of object key string");
            }
            Want::Colon => {
                if c != b':' {
                    return bad(i, "after object key");
                }
                f(Token::Colon);
                i += 1;
                want = Want::Value;
                continue;
            }
            Want::After => {
                let Some(&open) = stack.last() else {
                    return bad(i, "after top-level value");
                };
                if c == b',' {
                    f(Token::Comma);
                    want = if open == b'{' { Want::Key } else { Want::Value };
                } else if c == open + 2 {
                    f(Token::Close(c));
                    stack.pop();
                } else if open == b'{' {
                    return bad(i, "after object key:value pair");
                } else {
                    return bad(i, &format!("after array {element}"));
                }
                i += 1;
                continue;
            }
            _ => {}
        }
        // A value, a key, or the end of an empty list or object.
        match c {
            b']' | b'}'
                if (c == b']') == (want == Want::ValueOrClose)
                    && matches!(want, Want::ValueOrClose | Want::KeyOrClose) =>
            {
                f(Token::Close(c));
                stack.pop();
                i += 1;
                want = Want::After;
            }
            b'{' | b'[' => {
                if stack.len() >= MAX_DEPTH {
                    return Err(errors::new("exceeded max depth"));
                }
                stack.push(c);
                f(Token::Open(c));
                i += 1;
                want = if c == b'{' {
                    Want::KeyOrClose
                } else {
                    Want::ValueOrClose
                };
            }
            b'"' => {
                let start = i;
                i += 1;
                loop {
                    let Some(&c) = b.get(i) else { return end() };
                    match c {
                        b'"' => break,
                        b'\\' => {
                            let Some(&x) = b.get(i + 1) else { return end() };
                            let n = if x == b'u' { 6 } else { 2 };
                            let hex = &b[(i + 2).min(b.len())..(i + n).min(b.len())];
                            if !b"\"\\/bfnrtu".contains(&x)
                                || !hex.iter().all(u8::is_ascii_hexdigit)
                            {
                                let seq = quote_escape(&b[i..(i + n).min(b.len())]);
                                return Err(errors::new(format!(
                                    "invalid escape sequence {seq} in string"
                                )));
                            }
                            if i + n > b.len() {
                                return end();
                            }
                            i += n;
                        }
                        0..0x20 => return bad(i, "in string"),
                        _ => i += 1,
                    }
                }
                i += 1;
                f(Token::Str(&b[start..i]));
                want = if matches!(want, Want::Key | Want::KeyOrClose) {
                    Want::Colon
                } else {
                    Want::After
                };
            }
            b'-' | b'0'..=b'9' => {
                let n = match number_len(&b[i..]) {
                    Ok(n) => n,
                    Err(at) if i + at >= b.len() => return end(),
                    Err(at) => return bad(i + at, "in numeric literal"),
                };
                f(Token::Lit(&b[i..i + n]));
                i += n;
                want = Want::After;
            }
            b't' | b'f' | b'n' => {
                let lit: &[u8] = match c {
                    b't' => b"true",
                    b'f' => b"false",
                    _ => b"null",
                };
                for (k, x) in lit.iter().enumerate() {
                    match b.get(i + k) {
                        None => return end(),
                        Some(y) if y != x => {
                            let word = String::from_utf8_lossy(lit);
                            return bad(
                                i + k,
                                &format!("in literal {word} (expecting {:?})", *x as char),
                            );
                        }
                        _ => {}
                    }
                }
                f(Token::Lit(&b[i..i + lit.len()]));
                i += lit.len();
                want = Want::After;
            }
            _ => return bad(i, "looking for beginning of value"),
        }
    }
}

/// A malformed escape sequence as Go's errors quote it.
fn quote_escape(seq: &[u8]) -> String {
    match std::str::from_utf8(seq) {
        Ok(s)
            if s.chars().all(|c| {
                c != '`' && c != '\u{fffd}' && c != ' ' && crate::strconv::is_print(c)
            }) =>
        {
            format!("`{s}`")
        }
        _ => crate::strconv::quote_bytes(seq),
    }
}

/// The character at `i` as Go's errors quote it.
fn quote_char(b: &[u8], i: usize) -> String {
    match b[i] {
        b'\'' => r"'\''".into(),
        b'"' => "'\"'".into(),
        0x07 => r"'\a'".into(),
        0x08 => r"'\b'".into(),
        0x0b => r"'\v'".into(),
        0x0c => r"'\f'".into(),
        b'\n' => r"'\n'".into(),
        b'\r' => r"'\r'".into(),
        b'\t' => r"'\t'".into(),
        b'\\' => r"'\\'".into(),
        c @ (0..0x20 | 0x7f) => format!(r"'\x{c:02x}'"),
        c if c < 0x80 => format!("'{}'", c as char),
        c => {
            let tail = &b[i..(i + 4).min(b.len())];
            let s = String::from_utf8_lossy(tail);
            match s.chars().next() {
                Some(ch) if ch != '\u{fffd}' => format!("'{ch}'"),
                _ => format!(r"'\x{c:02x}'"),
            }
        }
    }
}

/// `json.Valid`.
pub fn valid(b: &[u8]) -> bool {
    scan(b, "value", &mut |_| {}).is_ok()
}

/// `json.Compact`: `b` without its insignificant space.
pub fn compact(b: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(b.len());
    scan(b, "value", &mut |t| match t {
        Token::Str(s) | Token::Lit(s) => out.extend_from_slice(s),
        Token::Open(c) | Token::Close(c) => out.push(c),
        Token::Comma => out.push(b','),
        Token::Colon => out.push(b':'),
    })?;
    Ok(out)
}

/// `json.Indent`: `b` with each member and item on its own line, which
/// starts with `prefix` and one `indent` per level.
pub fn indent(b: &[u8], prefix: &str, indent: &str) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(b.len() * 2);
    let mut depth = 0;
    let mut opened = false;
    let line = |out: &mut Vec<u8>, depth: usize| {
        out.push(b'\n');
        out.extend_from_slice(prefix.as_bytes());
        for _ in 0..depth {
            out.extend_from_slice(indent.as_bytes());
        }
    };
    scan(b, "value", &mut |t| {
        if let Token::Close(c) = t {
            depth -= 1;
            if !opened {
                line(&mut out, depth);
            }
            opened = false;
            out.push(c);
            return;
        }
        if opened {
            line(&mut out, depth);
            opened = false;
        }
        match t {
            Token::Open(c) => {
                out.push(c);
                depth += 1;
                opened = true;
            }
            Token::Comma => {
                out.push(b',');
                line(&mut out, depth);
            }
            Token::Colon => out.extend_from_slice(b": "),
            Token::Str(s) | Token::Lit(s) => out.extend_from_slice(s),
            Token::Close(_) => {}
        }
    })?;
    let end = b
        .iter()
        .rposition(|c| !matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
        .map_or(0, |i| i + 1);
    out.extend_from_slice(&b[end..]);
    Ok(out)
}

/// The value of a quoted JSON string; what is not valid is U+FFFD.
fn unquote(s: &[u8]) -> String {
    let s = &s[1..s.len() - 1];
    if !s.contains(&b'\\') {
        return String::from_utf8_lossy(s).into_owned();
    }
    let hex4 = |i: usize| {
        s.get(i..i + 4)
            .and_then(|h| u32::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())
    };
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] != b'\\' {
            out.push(s[i]);
            i += 1;
            continue;
        }
        let c = s[i + 1];
        i += 2;
        out.push(match c {
            b'b' => 8,
            b'f' => 12,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'u' => {
                let mut r = hex4(i).unwrap_or(0xfffd);
                i += 4;
                if (0xD800..0xDC00).contains(&r)
                    && s[i..].starts_with(b"\\u")
                    && let Some(lo @ 0xDC00..0xE000) = hex4(i + 2)
                {
                    r = 0x10000 + ((r - 0xD800) << 10) + (lo - 0xDC00);
                    i += 6;
                }
                let ch = char::from_u32(r).unwrap_or('\u{fffd}');
                out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                continue;
            }
            c => c,
        });
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `json.Unmarshal` into an `any`: numbers are floats, and the last of
/// repeated keys counts.
pub fn parse(b: &[u8]) -> Result<Value> {
    let mut stack: Vec<(Value, Option<String>)> = Vec::new();
    let mut top = Value::Null;
    let mut range = None;
    let mut key_next = false;
    fn put(stack: &mut [(Value, Option<String>)], top: &mut Value, v: Value) {
        match stack.last_mut() {
            Some((Value::Array(a), _)) => a.push(v),
            Some((Value::Object(m), k)) => {
                m.insert(k.take().unwrap_or_default(), v);
            }
            _ => *top = v,
        }
    }
    scan(b, "element", &mut |t| match t {
        Token::Open(c) => {
            key_next = c == b'{';
            let v = if key_next {
                Value::Object(BTreeMap::new())
            } else {
                Value::Array(Vec::new())
            };
            stack.push((v, None));
        }
        Token::Close(_) => {
            key_next = false;
            if let Some((v, _)) = stack.pop() {
                put(&mut stack, &mut top, v);
            }
        }
        Token::Comma => key_next = matches!(stack.last(), Some((Value::Object(_), _))),
        Token::Colon => key_next = false,
        Token::Str(s) => {
            let s = unquote(s);
            match stack.last_mut() {
                Some((_, k)) if key_next => *k = Some(s),
                _ => put(&mut stack, &mut top, Value::String(s)),
            }
        }
        Token::Lit(s) => {
            let v = match s {
                b"true" => Value::Bool(true),
                b"false" => Value::Bool(false),
                b"null" => Value::Null,
                n => {
                    let n = String::from_utf8_lossy(n);
                    let f = n.parse::<f64>().unwrap_or(f64::INFINITY);
                    if f.is_infinite() {
                        range.get_or_insert(crate::errorf!(
                            "json: cannot unmarshal number {n} into Go value of type float64"
                        ));
                    }
                    Value::Float(f)
                }
            };
            put(&mut stack, &mut top, v);
        }
    })?;
    match range {
        Some(e) => Err(e),
        None => Ok(top),
    }
}

/// Go's word for the kind of the JSON value `b` starts with.
fn kind_word(b: &[u8]) -> &'static str {
    match b.iter().find(|c| !c.is_ascii_whitespace()) {
        Some(b'{') => "object",
        Some(b'[') => "array",
        Some(b'"') => "string",
        Some(b't' | b'f') => "bool",
        Some(b'n') => "null",
        _ => "number",
    }
}

/// The direct members of the list or object `b`: key and raw value.
fn parts(b: &[u8]) -> Result<Vec<(String, RawMessage)>> {
    let base = b.as_ptr() as usize;
    let mut out: Vec<(String, RawMessage)> = Vec::new();
    let mut depth = 0;
    let mut key: Option<String> = None;
    let mut start = 0;
    let object = kind_word(b) == "object";
    let mut key_next = object;
    let mut open_at = 0;
    scan(b, "element", &mut |t| match t {
        Token::Str(s) | Token::Lit(s) => {
            let at = s.as_ptr() as usize - base;
            if depth == 1 && key_next {
                key = Some(unquote(s));
                key_next = false;
            } else if depth == 1 {
                out.push((key.take().unwrap_or_default(), RawMessage(s.to_vec())));
            }
            open_at = at + s.len();
        }
        Token::Open(c) => {
            open_at += b[open_at..].iter().position(|x| *x == c).unwrap_or(0);
            if depth == 1 {
                start = open_at;
            }
            open_at += 1;
            depth += 1;
        }
        Token::Close(c) => {
            open_at += b[open_at..].iter().position(|x| *x == c).unwrap_or(0) + 1;
            depth -= 1;
            if depth == 1 {
                out.push((
                    key.take().unwrap_or_default(),
                    RawMessage(b[start..open_at].to_vec()),
                ));
            }
        }
        Token::Comma => key_next = object && depth == 1,
        Token::Colon => {}
    })?;
    Ok(out)
}

/// `json.Unmarshal` into a `[]json.RawMessage`; null is an empty list.
pub fn raw_array(b: &[u8]) -> Result<Vec<RawMessage>> {
    let ps = parts(b)?;
    match kind_word(b) {
        "array" => Ok(ps.into_iter().map(|p| p.1).collect()),
        "null" => Ok(Vec::new()),
        k => Err(crate::errorf!(
            "json: cannot unmarshal {k} into Go value of type []jsontext.Value"
        )),
    }
}

/// The members of an object, in text order, each with its raw value
/// (repeated keys included); null has none.
pub fn raw_members(b: &[u8]) -> Result<Vec<(String, RawMessage)>> {
    let ps = parts(b)?;
    match kind_word(b) {
        "object" => Ok(ps),
        "null" => Ok(Vec::new()),
        k => Err(crate::errorf!(
            "json: cannot unmarshal {k} into Go value of type map[string]jsontext.Value"
        )),
    }
}

/// `json.Unmarshal` into a `map[string]json.RawMessage`.
pub fn raw_object(b: &[u8]) -> Result<BTreeMap<String, RawMessage>> {
    raw_members(b).map(|ms| ms.into_iter().collect())
}

/// `json.Unmarshal` into a `string`; null leaves "".
pub fn parse_string(b: &[u8]) -> Result<String> {
    match parse(b)? {
        Value::String(s) => Ok(s),
        Value::Null => Ok(String::new()),
        _ => Err(crate::errorf!(
            "json: cannot unmarshal {} into Go value of type string",
            kind_word(b)
        )),
    }
}

/// `json.Unmarshal` into a `float64`; null leaves 0.
pub fn parse_f64(b: &[u8]) -> Result<f64> {
    match parse(b)? {
        Value::Float(f) => Ok(f),
        Value::Null => Ok(0.0),
        _ => Err(crate::errorf!(
            "json: cannot unmarshal {} into Go value of type float64",
            kind_word(b)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc<T: ToJson + ?Sized>(v: &T, h: bool) -> String {
        match marshal_with(v, h) {
            Ok(b) => String::from_utf8(b).unwrap(),
            Err(e) => format!("ERR {e}"),
        }
    }

    // Expected values are what Go 1.27.5 prints.
    #[test]
    fn strings() {
        let s = "a<>&\u{2028}\u{2029}\x00\x01\x08\x0c\n\r\t\x1f\x7f\"\\/é\u{1F600}";
        assert_eq!(
            enc(s, true),
            "\"a\\u003c\\u003e\\u0026\\u2028\\u2029\\u0000\\u0001\\b\\f\\n\\r\\t\\u001f\x7f\\\"\\\\/é😀\""
        );
        assert_eq!(
            enc(s, false),
            "\"a<>&\\u2028\\u2029\\u0000\\u0001\\b\\f\\n\\r\\t\\u001f\x7f\\\"\\\\/é😀\""
        );
    }

    #[test]
    fn floats() {
        for (f, want) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.5, "1.5"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (123456789012345678901234.0, "1.2345678901234569e+23"),
            (1e-6, "0.000001"),
            (9.99e-7, "9.99e-7"),
            (1.5e-10, "1.5e-10"),
            (-2.5e-300, "-2.5e-300"),
            (5e-324, "5e-324"),
            (f64::MAX, "1.7976931348623157e+308"),
            (f64::NAN, "ERR json: unsupported value: NaN"),
            (f64::NEG_INFINITY, "ERR json: unsupported value: -Inf"),
        ] {
            assert_eq!(enc(&f, false), want);
        }
        assert_eq!(enc(&0.1f32, false), "0.1");
        assert_eq!(enc(&3.4e38f32, false), "3.4e+38");
        // Halfway between two shortest forms: the even digit, as in Go.
        assert_eq!(enc(&2f64.powi(-25), false), "2.9802322387695312e-8");
        assert_eq!(
            enc(&f64::from_bits(0x3fc7_6e20_0000_0000), false),
            "0.18304824829101562"
        );
        assert_eq!(enc(&f32::from_bits(0x435e_3400), false), "222.20312");
    }

    #[test]
    fn raw() {
        let s = "{ \"a\" : [ 1 , \"<\u{2028}\\u003c\" ] , \"b\":{ } }";
        assert_eq!(
            enc(&RawMessage::from(s), true),
            r#"{"a":[1,"\u003c\u2028\u003c"],"b":{}}"#
        );
        assert_eq!(
            enc(&RawMessage::from(s), false),
            r#"{"a":[1,"<\u2028\u003c"],"b":{}}"#
        );
        assert_eq!(enc(&RawMessage::default(), false), "null");
        for (s, want) in [
            ("{", "unexpected end of JSON input"),
            (
                "[1,]",
                "invalid character ']' looking for beginning of value",
            ),
            ("{\"a\" 1}", "invalid character '1' after object key"),
            ("1 2", "invalid character '2' after top-level value"),
            ("01", "invalid character '1' after top-level value"),
            ("[1 2]", "invalid character '2' after array value"),
            ("\"\x01\"", r"invalid character '\x01' in string"),
            ("\"\\x\"", r"invalid escape sequence `\x` in string"),
            ("\"\\u12g4\"", r"invalid escape sequence `\u12g4` in string"),
            ("-", "unexpected end of JSON input"),
            ("1.", "unexpected end of JSON input"),
            (
                "{\"a\":1,}",
                "invalid character '}' looking for beginning of object key string",
            ),
            (
                "{\"a\":1 \"b\"",
                "invalid character '\"' after object key:value pair",
            ),
            ("nul", "unexpected end of JSON input"),
            ("[}", "invalid character '}' looking for beginning of value"),
            ("x", "invalid character 'x' looking for beginning of value"),
        ] {
            assert_eq!(compact(s.as_bytes()).unwrap_err().to_string(), want, "{s}");
        }
    }

    #[test]
    fn indents() {
        let got = indent(
            br#"{"a":[],"b":{},"c":[1,{"d":[ ]}], "e" : "x:,{" }"#,
            "",
            "  ",
        )
        .unwrap();
        let want = "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    1,\n    {\n      \"d\": []\n    }\n  ],\n  \"e\": \"x:,{\"\n}";
        assert_eq!(String::from_utf8(got).unwrap(), want);
        assert_eq!(indent(b" [1] \n ", "", "  ").unwrap(), b"[\n  1\n] \n ");
    }

    #[test]
    fn maps_and_numbers() {
        let m: HashMap<i64, &str> = [(10, "a"), (9, "b"), (-1, "c")].into();
        assert_eq!(enc(&m, true), r#"{"-1":"c","10":"a","9":"b"}"#);
        assert_eq!(enc(&Number::default(), true), "0");
        assert_eq!(enc(&Number::from("1.50"), true), "1.50");
        assert!(enc(&Number::from("x"), true).starts_with("ERR "));
        assert_eq!(enc(&(None as Option<i64>), true), "null");
    }

    #[test]
    fn parses() {
        let v = parse(br#" {"b":[1,"x\u00e9\ud83d\ude00\ud800",true,null],"a":{"c":1},"a":2} "#)
            .unwrap();
        assert_eq!(
            enc(&v, true),
            "{\"a\":2,\"b\":[1,\"xé😀\u{fffd}\",true,null]}"
        );
        let raw = raw_array(br#"[ 1 , {"a" : [2]}, [ ], "]" ]"#).unwrap();
        let got: Vec<_> = raw.iter().map(RawMessage::as_str).collect();
        assert_eq!(got, ["1", r#"{"a" : [2]}"#, "[ ]", "\"]\""]);
        let ms = raw_members(br#"{"a" : "{", "b": {"c":{}} , "d":[1]}"#).unwrap();
        let got: Vec<_> = ms.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(got, [("a", "\"{\""), ("b", r#"{"c":{}}"#), ("d", "[1]")]);
        assert_eq!(
            raw_array(b"{}").unwrap_err().to_string(),
            "json: cannot unmarshal object into Go value of type []jsontext.Value"
        );
        assert_eq!(
            parse(b"[1 2]").unwrap_err().to_string(),
            "invalid character '2' after array element"
        );
    }
}
