//! Package coreprops reads and writes a package's core properties, the
//! OPC part (ECMA-376 Part 2, section 11) Office keeps at
//! docProps/core.xml: title, subject, creator, keywords, description,
//! last modified by, revision, category, content status, created and
//! modified. It is part of the shared engine and imports no format; each
//! CLI shows the read model in its read summary and writes through Set
//! inside its own plan transaction.
//!
//! The part is found through the package relationship whose type ends in
//! /core-properties (ctypes.RelMetadataCoreProperties; Office-authored
//! files in the corpora also use the officeDocument spelling, which
//! ctypes.Is accepts), never by name. The read model holds only what the
//! part says: an element that is absent is absent, an empty one is "",
//! and a value is its decoded text, never normalised.
//!
//! Child order: CT_CoreProperties is an xsd:all (opc-coreProperties.xsd,
//! the pinned ECMA-376 Part 2 schema the conformance gate loads), so any
//! order is valid and there is no order table to read; a new element is
//! placed at the end of the root (edit.Into), and a new part lists its
//! elements in this package's field order, which is the order Office
//! writes (see Fields).
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod coreprops;
mod write;

pub use coreprops::*;
pub use write::*;
