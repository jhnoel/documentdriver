//! Package ctypes is the one table of OPC content types and relationship
//! types the engine writes and checks. Every entry was observed in
//! Office-authored files (docProps/app.xml names Word, PowerPoint, Excel
//! or Visio), never written from memory: provenance.json names, per
//! entry, the file it was first seen in and how many Word, PowerPoint,
//! Excel and Visio files use it. The constants and tables in
//! table_gen.rs were generated from it by the Go program this one was
//! ported from; there is no generator now, so an entry is added to both by
//! hand.
//!
//! The package knows nothing about a document format; every format imports
//! it. Code outside this package and tests must not
//! spell a content type or relationship type literally
//! (AGENTS.md, Architecture rules).
#![forbid(unsafe_code)]

mod ctypes;
#[cfg(test)]
mod ctypes_test;
#[rustfmt::skip] // a generated table, one entry a line
mod table_gen;

pub use ctypes::*;
pub use table_gen::*;
