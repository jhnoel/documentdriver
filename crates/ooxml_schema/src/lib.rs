//! Package schema holds the tables generated from the pinned ECMA-376
//! transitional schemas, one per vocabulary: PresentationML (prefix p),
//! DrawingML main (a), WordprocessingML (w), SpreadsheetML (x) and the
//! shared common simple types (s). For each tabulated complex type a table
//! gives its children in schema order (slots), its attributes' simple
//! types, and the facets of those simple types. Code that orders children
//! or validates a value before writing it reads these tables; nothing
//! hand-writes an enumeration or a child order.
//!
//! Two small tables hold simple types WordprocessingML attributes use from
//! other schemas: the relationship reference (prefix r, r:ST_RelationshipId)
//! and the XML namespace (prefix xml, the type of xml:space, from the W3C
//! xml.xsd the zip lacks). The Visio vocabulary (prefix v) is generated
//! by tools/vsdorder from the MS-VSDX schema and the Visio-authored corpus
//! and is keyed by element name, not complex-type name (see v_lookup.go).
//! The WordprocessingML and SpreadsheetML content
//! models (ContentModel, RootType) add what an integrity check needs and
//! the slot tables leave out: order ranks, occurrence counts, required
//! children and attributes, wildcards, for every complex type of wml.xsd
//! and sml.xsd.
//!
//! Names are qualified by the table prefix, whatever prefix a document
//! uses: "a:CT_TextParagraph", "w:ST_Jc", "s:ST_OnOff". The package is
//! shared by every format and imports nothing format-specific.
#![forbid(unsafe_code)]

#[rustfmt::skip] // a generated table, one entry a line
mod dml_table;
mod model;
mod pattern;
#[rustfmt::skip] // a generated table, one entry a line
mod pml_table;
#[rustfmt::skip] // a generated table, one entry a line
mod rel_table;
mod schema;
#[cfg(test)]
mod schema_test;
#[rustfmt::skip] // a generated table, one entry a line
mod shared_table;
#[rustfmt::skip] // a generated table, one entry a line
mod sml_model_table;
#[rustfmt::skip] // a generated table, one entry a line
mod sml_table;
mod v_lookup;
#[rustfmt::skip] // a generated table, one entry a line
mod v_table;
mod values;
#[rustfmt::skip] // a generated table, one entry a line
mod wml_model_table;
#[rustfmt::skip] // a generated table, one entry a line
mod wml_table;
#[rustfmt::skip] // a generated table, one entry a line
mod xml_table;

use dml_table::*;
pub use model::*;
pub use pattern::*;
use pml_table::*;
use rel_table::*;
pub use schema::*;
use shared_table::*;
use sml_model_table::*;
use sml_table::*;
use v_lookup::*;
use v_table::*;
pub use values::*;
use wml_model_table::*;
use wml_table::*;
use xml_table::*;
