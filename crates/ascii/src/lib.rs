//! Package ascii holds ASCII-only case mapping and character classes:
//! the semantics of Rust's to_ascii_lowercase, eq_ignore_ascii_case and
//! is_ascii_digit that the docx port and the HTML tokenizer depend on,
//! where the Unicode-aware strings and unicode functions answer
//! differently (strings.ToLower maps 'İ'; strings.EqualFold folds
//! U+212A KELVIN SIGN to 'k'). It imports only the standard library.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod ascii;

pub use ascii::*;
