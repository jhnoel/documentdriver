//! Package apply runs a docx plan: open the package as a plan transaction,
//! repair paragraph identity, run the operations in their change mode,
//! check the result against the integrity gate and save it. Run
//! returns a Result value (outcome, diagnostic, report of the operations
//! that applied, changed parts and the markup of the changed paragraphs
//! from the HTML projection of the saved snapshot); the CLI renders it.
//!
//! A plan that changes nothing writes nothing, not even the repair of a
//! duplicate paragraph id.
#![forbid(unsafe_code)]
// Nodes key maps by identity, never by what they hold; the hooks of
// Options are optional shared closures.
#![allow(clippy::mutable_key_type, clippy::type_complexity)]

mod aliases;
mod apply;
mod boxcopies;
mod changed;
mod deleted;
mod narrow;
mod readhash;
mod refused;
mod things;
mod units;

pub(crate) use aliases::*;
pub use apply::*;
pub(crate) use boxcopies::*;
pub use changed::*;
pub(crate) use deleted::*;
pub(crate) use narrow::*;
pub(crate) use readhash::*;
pub use things::*;
pub use units::*;

#[cfg(test)]
mod affected_law_test;
#[cfg(test)]
mod aliases_test;
#[cfg(test)]
mod bookmark_copies_test;
#[cfg(test)]
mod boxcopies_test;
#[cfg(test)]
mod cell_paragraphs_test;
#[cfg(test)]
mod chrome_share_test;
#[cfg(test)]
mod comment_run_test;
#[cfg(test)]
mod custom_xml_test;
#[cfg(test)]
mod damaged_packages_test;
#[cfg(test)]
mod delete_last_effects_test;
#[cfg(test)]
mod direction_test;
#[cfg(test)]
mod document_replace_test;
#[cfg(test)]
mod edits_test;
#[cfg(test)]
mod field_edge_test;
#[cfg(test)]
mod insert_object_character_test;
#[cfg(test)]
mod laws_bookmark_test;
#[cfg(test)]
mod laws_chrome_test;
#[cfg(test)]
mod laws_comment_ops_test;
#[cfg(test)]
mod laws_comment_test;
#[cfg(test)]
mod laws_convert_test;
#[cfg(test)]
mod laws_delete_test;
#[cfg(test)]
mod laws_document_test;
#[cfg(test)]
mod laws_find_test;
#[cfg(test)]
mod laws_list_test;
#[cfg(test)]
mod laws_properties_test;
#[cfg(test)]
mod laws_replace_place_test;
#[cfg(test)]
mod laws_replace_test;
#[cfg(test)]
mod laws_section_test;
#[cfg(test)]
mod laws_settle_by_test;
#[cfg(test)]
mod laws_table_test;
#[cfg(test)]
mod laws_test;
#[cfg(test)]
mod laws_text_test;
#[cfg(test)]
mod made_content_test;
#[cfg(test)]
mod numbering_revision_test;
#[cfg(test)]
mod other_forms_test;
#[cfg(test)]
mod page_break_test;
#[cfg(test)]
mod range_marker_test;
#[cfg(test)]
mod read_forms_test;
#[cfg(test)]
mod redline_test;
#[cfg(test)]
mod redundant_format_test;
#[cfg(test)]
mod scaling_test;
#[cfg(test)]
mod section_header_test;
#[cfg(test)]
mod split_join_test;
#[cfg(test)]
mod story_ids_test;
#[cfg(test)]
mod table_addresses_test;
#[cfg(test)]
mod table_structure_test;
#[cfg(test)]
mod track_sequence_test;
#[cfg(test)]
mod unique_text_test;
#[cfg(test)]
mod word_styles_test;
