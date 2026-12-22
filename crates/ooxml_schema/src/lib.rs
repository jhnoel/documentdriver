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
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

// PORT: not generated: gen_schema.go (build constraints exclude it).
mod dml_table;
mod model;
mod pml_table;
mod rel_table;
mod schema;
mod shared_table;
mod sml_model_table;
mod sml_table;
mod v_lookup;
mod v_table;
mod values;
mod wml_model_table;
mod wml_table;
mod xml_table;

pub use dml_table::*;
pub use model::*;
pub use pml_table::*;
pub use rel_table::*;
pub use schema::*;
pub use shared_table::*;
pub use sml_model_table::*;
pub use sml_table::*;
pub use v_lookup::*;
pub use v_table::*;
pub use values::*;
pub use wml_model_table::*;
pub use wml_table::*;
pub use xml_table::*;
