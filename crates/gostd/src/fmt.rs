//! Go's `fmt` verbs that Rust's `format!` lacks, as wrappers to put in
//! a `format!` argument: `format!("{} is {}", Q(name), V(1e6))`.
//!
//! What needs no wrapper: `%s` and `%d` are `{}`, `%-8s` is `{:<8}`,
//! `%-*s` is `{:<w$}`, `%04d` is `{:04}`, `%02X` is `{:02X}` and `%t` is `{}`.
//! `%.2f` is `F(v, 2)`: `{:.2}` differs only for infinities.
use crate::strconv;
use crate::unicode::utf8;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{Display, Formatter, Result};
use std::rc::Rc;

/// `%q`: a quoted string, character or `[...]` of quoted elements.
#[derive(Clone, Copy)]
pub struct Q<T>(pub T);

/// `%v`: Go's default form; floats as `%g` (`1e+06`), slices
/// as `[a b]`, maps as `map[k:v]` in key order, an absent value as
/// `<nil>`, and a `char` as Go prints a rune: its number.
#[derive(Clone, Copy)]
pub struct V<T>(pub T);

/// `%x` of bytes or a string: two lower case digits per byte.
#[derive(Clone, Copy)]
pub struct X<T>(pub T);

/// `%U` of a character: `U+0041`.
#[derive(Clone, Copy)]
pub struct U(pub char);

/// `%g`: the shortest form.
#[derive(Clone, Copy)]
pub struct G(pub f64);

/// `%.Ng`: at most `.1` significant digits.
#[derive(Clone, Copy)]
pub struct Gp(pub f64, pub i64);

/// `%.Nf`: `.1` digits after the point.
#[derive(Clone, Copy)]
pub struct F(pub f64, pub i64);

/// What `Q` takes.
pub trait Quoted {
    /// Appends the `%q` form.
    fn quoted(&self, out: &mut String);
}

/// What `V` takes.
pub trait Valued {
    /// Appends the `%v` form.
    fn valued(&self, out: &mut String);
}

impl<T: Quoted> Display for Q<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let mut s = String::new();
        self.0.quoted(&mut s);
        f.pad(&s)
    }
}
impl<T: Valued> Display for V<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let mut s = String::new();
        self.0.valued(&mut s);
        f.pad(&s)
    }
}
impl<T: AsRef<[u8]>> Display for X<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        self.0
            .as_ref()
            .iter()
            .try_for_each(|b| write!(f, "{b:02x}"))
    }
}
impl Display for U {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "U+{:04X}", self.0 as u32)
    }
}
impl Display for G {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.pad(&g(self.0))
    }
}
impl Display for Gp {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.pad(&strconv::format_float(self.0, 'g', self.1, 64))
    }
}
impl Display for F {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.pad(&strconv::format_float(self.0, 'f', self.1, 64))
    }
}

/// Writes `[a b c]`.
fn list<T>(out: &mut String, items: &[T], mut each: impl FnMut(&T, &mut String)) {
    out.push('[');
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        each(x, out);
    }
    out.push(']');
}

impl Quoted for str {
    fn quoted(&self, out: &mut String) {
        out.push_str(&strconv::quote(self));
    }
}
impl Quoted for String {
    fn quoted(&self, out: &mut String) {
        self.as_str().quoted(out);
    }
}
impl Quoted for Cow<'_, str> {
    fn quoted(&self, out: &mut String) {
        self.as_ref().quoted(out);
    }
}
impl Quoted for char {
    fn quoted(&self, out: &mut String) {
        out.push_str(&strconv::quote_rune(*self));
    }
}
impl Quoted for crate::Error {
    fn quoted(&self, out: &mut String) {
        self.to_string().quoted(out);
    }
}
/// The bytes of a Go string that may not be UTF-8 (not a list of numbers).
impl Quoted for [u8] {
    fn quoted(&self, out: &mut String) {
        out.push_str(&strconv::quote_bytes(self));
    }
}
impl Quoted for Vec<u8> {
    fn quoted(&self, out: &mut String) {
        self.as_slice().quoted(out);
    }
}
impl<const N: usize> Quoted for [u8; N] {
    fn quoted(&self, out: &mut String) {
        self.as_slice().quoted(out);
    }
}
impl<T: Quoted + ?Sized> Quoted for &T {
    fn quoted(&self, out: &mut String) {
        (**self).quoted(out);
    }
}
macro_rules! quoted_lists {
    ($($t:ty),*) => {$(
        impl Quoted for [$t] {
            fn quoted(&self, out: &mut String) {
                list(out, self, |x, out| x.quoted(out));
            }
        }
        impl Quoted for Vec<$t> {
            fn quoted(&self, out: &mut String) {
                self.as_slice().quoted(out);
            }
        }
        impl<const N: usize> Quoted for [$t; N] {
            fn quoted(&self, out: &mut String) {
                self.as_slice().quoted(out);
            }
        }
    )*};
}
quoted_lists!(String, &str, char, Cow<'_, str>);

impl Valued for f64 {
    fn valued(&self, out: &mut String) {
        strconv::float_text(out, *self, 'g', -1, 64);
    }
}
impl Valued for f32 {
    fn valued(&self, out: &mut String) {
        strconv::float_text(out, *self as f64, 'g', -1, 32);
    }
}
impl Valued for char {
    fn valued(&self, out: &mut String) {
        (*self as u32).valued(out);
    }
}
macro_rules! valued_display {
    ($($t:ty),*) => {$(
        impl Valued for $t {
            fn valued(&self, out: &mut String) {
                out.push_str(&self.to_string());
            }
        }
    )*};
}
valued_display!(
    str,
    String,
    Cow<'_, str>,
    bool,
    crate::Error,
    i8,
    i16,
    i32,
    i64,
    isize,
    u8,
    u16,
    u32,
    u64,
    usize
);

impl<T: Valued> Valued for [T] {
    fn valued(&self, out: &mut String) {
        list(out, self, |x, out| x.valued(out));
    }
}
impl<T: Valued, const N: usize> Valued for [T; N] {
    fn valued(&self, out: &mut String) {
        self.as_slice().valued(out);
    }
}
impl<T: Valued> Valued for Vec<T> {
    fn valued(&self, out: &mut String) {
        self.as_slice().valued(out);
    }
}
impl<T: Valued> Valued for Option<T> {
    fn valued(&self, out: &mut String) {
        match self {
            Some(v) => v.valued(out),
            None => out.push_str("<nil>"),
        }
    }
}
impl<T: Valued + ?Sized> Valued for &T {
    fn valued(&self, out: &mut String) {
        (**self).valued(out);
    }
}
impl<T: Valued + ?Sized> Valued for Rc<T> {
    fn valued(&self, out: &mut String) {
        (**self).valued(out);
    }
}

/// Writes `map[k:v k:v]`.
fn map<'a, K: Valued + 'a, T: Valued + 'a>(
    out: &mut String,
    items: impl Iterator<Item = (&'a K, &'a T)>,
) {
    out.push_str("map[");
    for (i, (k, v)) in items.enumerate() {
        if i > 0 {
            out.push(' ');
        }
        k.valued(out);
        out.push(':');
        v.valued(out);
    }
    out.push(']');
}
impl<K: Valued, T: Valued> Valued for BTreeMap<K, T> {
    fn valued(&self, out: &mut String) {
        map(out, self.iter());
    }
}
impl<K: Valued + Ord, T: Valued, H> Valued for HashMap<K, T, H> {
    fn valued(&self, out: &mut String) {
        let mut items: Vec<_> = self.iter().collect();
        items.sort_by(|a, b| a.0.cmp(b.0));
        map(out, items.into_iter());
    }
}

/// `%v` of a float64.
pub fn v_f64(f: f64) -> String {
    V(f).to_string()
}
/// `%g` of a float64 (the exponent form from 1e6).
pub fn g(f: f64) -> String {
    V(f).to_string()
}
/// `%q` of a string.
pub fn q(s: &str) -> String {
    strconv::quote(s)
}
/// `%q` of a rune.
pub fn q_char(r: char) -> String {
    strconv::quote_rune(r)
}
/// `%v` of a `[]string`: `[a b]`.
pub fn v_strs<S: AsRef<str>>(items: &[S]) -> String {
    let mut out = String::new();
    list(&mut out, items, |x, out| out.push_str(x.as_ref()));
    out
}
/// `%q` of a `[]string`: `["a" "b"]`.
pub fn q_strs<S: AsRef<str>>(items: &[S]) -> String {
    let mut out = String::new();
    list(&mut out, items, |x, out| x.as_ref().quoted(out));
    out
}
/// `%x` of bytes.
pub fn x(b: &[u8]) -> String {
    X(b).to_string()
}
/// `%s` of bytes that may not be UTF-8 cannot be a Rust string: this
/// gives U+FFFD for each invalid byte.
pub fn s_bytes(b: &[u8]) -> String {
    utf8::lossy(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbs() {
        let strs = vec!["a".to_string(), "b c".to_string()];
        assert_eq!(
            format!("{} {} {}", Q("a\n"), Q('x'), Q(&strs)),
            r#""a\n" 'x' ["a" "b c"]"#
        );
        assert_eq!(
            format!("{} {}", Q(&b"\xff"[..]), Q(&strs[0])),
            r#""\xff" "a""#
        );
        assert_eq!(
            format!("{} {} {}", V(1e5), V(1e6), V(1e-5)),
            "100000 1e+06 1e-05"
        );
        assert_eq!(
            format!("{} {} {}", V(&strs), V([1.5, 2.0]), V('A')),
            "[a b c] [1.5 2] 65"
        );
        assert_eq!(
            format!("{} {}", V(None::<i64>), V(BTreeMap::from([("k", 1)]))),
            "<nil> map[k:1]"
        );
        assert_eq!(
            format!("{} {} {}", X(b"\x01\xab"), U('\r'), U('\u{1f600}')),
            "01ab U+000D U+1F600"
        );
        assert_eq!(
            format!(
                "{} {} {}",
                F(2.345, 1),
                Gp(1234.5, 3),
                F(f64::NEG_INFINITY, 1)
            ),
            "2.3 1.23e+03 -Inf"
        );
        assert_eq!(
            (v_strs(&["a", "b"]), q_strs::<&str>(&[])),
            ("[a b]".into(), "[]".into())
        );
    }
}
