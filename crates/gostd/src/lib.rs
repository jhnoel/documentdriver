//! What the port needs from Go's standard library, with Go's exact
//! observable behaviour, on Rust's std alone.
#![forbid(unsafe_code)]

pub mod base64;
pub mod big;
pub mod errors;
pub mod flate;
pub mod fmt;
pub mod hash;
pub mod hex;
pub mod html;
pub mod image;
pub mod json;
pub mod math;
pub mod os;
pub mod path;
pub mod rand;
pub mod sort;
pub mod strconv;
pub mod strings;
pub mod time;
pub mod unicode;
pub mod url;
pub mod zip;

pub use errors::{Error, ErrorValue, Result};
