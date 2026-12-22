//! Package ctypes is the one table of OPC content types and relationship
//! types the engine writes and checks. Every entry was observed in
//! Office-authored files (docProps/app.xml names Word, PowerPoint, Excel
//! or Visio), never written from memory: provenance.json names, per
//! entry, the file it was first seen in and how many Word, PowerPoint,
//! Excel and Visio files use it. The constants and tables in
//! table_gen.go are generated from it by tools/ctypesgen (go generate);
//! a drift test fails when they differ.
//!
//! The package knows nothing about a document format; every format imports
//! it. Code outside this package, its generator and tests must not
//! spell a content type or relationship type literally (enforced by
//! internal/archtest).
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod ctypes;
mod table_gen;

pub use ctypes::*;
pub use table_gen::*;
