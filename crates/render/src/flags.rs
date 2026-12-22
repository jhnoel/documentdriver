use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Result is the JSON result of one render, shared by the CLIs that
/// rasterise through this package: the file written, its size in
/// pixels, the page size in points as the read views format it
/// (geom.FormatNum, as a json.Number), the scale, whether the page
/// was hidden, and the key of numbered marks.
///
/// (Go: `Result`)
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub struct RenderResult {
    #[tag(json = "saved")]
    pub saved: String,
    #[tag(json = "px")]
    pub px: [i64; 2],
    #[tag(json = "size")]
    pub size: [gostd::json::Number; 2],
    #[tag(json = "scale")]
    pub scale: f64,
    #[tag(json = "hidden")]
    pub hidden: bool,
    #[tag(json = "key")]
    pub key: Vec<KeyEntry>,
}

impl KeyEntry {
    /// MarshalJSON returns the JSON form of k as a render result's key
    /// shows it: n and id.
    pub fn marshal_json(&self) -> std::result::Result<Vec<u8>, gostd::Error> {
        todo!()
    }

    /// UnmarshalJSON reads the JSON form of a render result's key, n
    /// and id, into k.
    pub fn unmarshal_json(&mut self, b: &[u8]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// ParseOverlay parses a --overlay value: a comma-separated list of
/// ids, sites or glue (an empty value selects nothing). It reports a
/// word that is none of those, for the caller to wrap as a usage
/// error on the flag.
pub fn parse_overlay(s: &str) -> std::result::Result<Overlay, gostd::Error> {
    todo!()
}

/// ParseScale parses a --scale value as a positive number, for the
/// caller to wrap as a usage error on the flag. The caller supplies
/// DefaultScale when the flag is absent; an empty value is not a
/// positive number. Infinity and NaN (which ParseFloat accepts) are
/// not a positive number either.
pub fn parse_scale(s: &str) -> std::result::Result<f64, gostd::Error> {
    todo!()
}
