//! Package docs holds the documents that ship inside the program: the
//! docx plan JSON Schema, which tools/schemagen generates from the
//! operation table (its staleness test keeps the committed file current)
//! and `documentdriver docx help schema` prints as committed.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod schema;

pub use schema::*;
