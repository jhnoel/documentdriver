//! Package ops applies plans: ordered operations run against an in-memory
//! working copy, all or nothing. Each plan returns the changed objects, the
//! hazards (stale_connector, dangling_glue, group_frame, text_overflow,
//! stale_picture) and the parts touched.
//! Hazards are reported, never fixed.
#![forbid(unsafe_code)]

mod aliases;
mod checks;
mod copies;
mod debug;
mod document_properties;
mod glue;
mod group;
mod image_file;
mod names;
mod notes_master;
mod object;
mod op_notes;
mod paint;
mod pathspec;
mod picture;
mod plan_;
mod refusal;
mod replace_document;
mod set;
mod slide;
mod slide_add;
mod slide_duplicate;
mod slide_notes;
mod table;
mod table_add;
mod table_lines;
mod table_shape;
mod text;
mod text_block;
mod text_timing;
mod tx;
mod validate;

pub use aliases::*;
pub(crate) use checks::*;
pub use copies::*;
pub use debug::*;
pub use document_properties::*;
pub(crate) use glue::*;
pub use group::*;
pub(crate) use image_file::*;
pub(crate) use names::*;
pub use object::*;
pub use op_notes::*;
pub use paint::*;
pub use pathspec::*;
pub(crate) use picture::*;
pub use plan_::*;
pub(crate) use refusal::*;
pub use replace_document::*;
pub use set::*;
pub use slide::*;
pub use slide_add::*;
pub use slide_duplicate::*;
pub use slide_notes::*;
pub use table::*;
pub use table_add::*;
pub(crate) use table_lines::*;
pub use table_shape::*;
pub use text::*;
pub use text_block::*;
pub use tx::*;
pub(crate) use validate::*;
