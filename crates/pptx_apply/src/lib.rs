//! Package apply runs a plan against a deck and builds the edit result:
//! the objects the plan changed, re-projected exactly as `pptx read --json`
//! shows them, the ids its aliases were bound to, the hazards the read
//! model finds on the result, and the parts it touched. Writing goes
//! through internal/pptx/ops only; this package reads the result back through
//! the read model, which internal/pptx/ops never sees. The transaction,
//! dry run and result envelope are internal/plan's; this package adds the
//! slide, the units and the read-model hazards (stale_connector,
//! dangling_glue, group_frame, off_page), and on the objects it changed also
//! text_overflow, stale_picture and off_page across an edge.
#![forbid(unsafe_code)]

mod apply;
mod box_hint;
mod copies;
mod table_lines;

pub use apply::*;
pub(crate) use copies::*;
pub use plan::{hazards_help, not_replaceable_help};
pub(crate) use table_lines::*;

#[cfg(test)]
mod aliases_test;
#[cfg(test)]
mod changed_test;
#[cfg(test)]
mod corpus_test;
#[cfg(test)]
mod deck_test;
#[cfg(test)]
mod field_test;
#[cfg(test)]
mod glue_test;
#[cfg(test)]
mod hazards_test;
#[cfg(test)]
mod laws_cross_test;
#[cfg(test)]
mod laws_equation_test;
#[cfg(test)]
mod laws_find_test;
#[cfg(test)]
mod laws_geometry_test;
#[cfg(test)]
mod laws_notes_test;
#[cfg(test)]
mod laws_picture_test;
#[cfg(test)]
mod laws_properties_test;
#[cfg(test)]
mod laws_set_test;
#[cfg(test)]
mod laws_shape_text_test;
#[cfg(test)]
mod laws_slide_add_test;
#[cfg(test)]
mod laws_slide_duplicate_test;
#[cfg(test)]
mod laws_slide_test;
#[cfg(test)]
mod laws_table_add_test;
#[cfg(test)]
mod laws_table_shape_test;
#[cfg(test)]
mod laws_table_test;
#[cfg(test)]
mod laws_test;
#[cfg(test)]
mod laws_text_ops_test;
#[cfg(test)]
mod laws_text_test;
#[cfg(test)]
mod names_test;
#[cfg(test)]
mod read_test;
#[cfg(test)]
mod scaling_test;
#[cfg(test)]
mod slide_ids_test;
#[cfg(test)]
mod stored_test;
#[cfg(test)]
#[path = "../../opc/src/testdeck_test.rs"]
mod testdeck_test;
#[cfg(test)]
mod text_timing_test;
