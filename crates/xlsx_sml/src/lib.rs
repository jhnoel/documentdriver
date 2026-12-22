//! Package sml is the SpreadsheetML vocabulary every xlsx package shares:
//! the namespaces, the small attribute grammars (indexes, booleans), the
//! _xHHHH_ string escape, and readers of the workbook's sheet and defined
//! name entries and of a table part, over trees their callers parsed.
//!
//! It is a leaf: it imports the tree, opc, ctypes and formula packages
//! and no other xlsx package, so the integrity check can use it without
//! depending on the sheet scanner it checks. It never parses a part (no
//! Part.Tree or tree.Parse*): callers in archtest's xlsxTreeFiles do, and
//! pass nodes here.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod dxfattr;
mod entries;
mod escape;
mod mainpart;
mod sml;
mod table;
mod workbook;

pub use dxfattr::*;
pub use entries::*;
pub use escape::*;
pub use mainpart::*;
pub use sml::*;
pub use table::*;
pub use workbook::*;
