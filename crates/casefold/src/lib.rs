//! Package casefold is the case-insensitive matching of the find
//! commands: simple Unicode case folding, one rune to one rune, with no
//! locale tailoring (docs/contract.md, xlsx find details). It was
//! internal/xlsx/model.Fold; vsdx find uses it too.
#![forbid(unsafe_code)]

mod casefold;
#[cfg(test)]
mod casefold_test;

pub use casefold::*;
