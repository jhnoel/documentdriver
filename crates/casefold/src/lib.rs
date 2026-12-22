//! Package casefold is the case-insensitive matching of the find
//! commands: simple Unicode case folding, one rune to one rune, with no
//! locale tailoring (docs/contract.md, xlsx find details). It was
//! internal/xlsx/model.Fold; vsdx find uses it too.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod casefold;

pub use casefold::*;
