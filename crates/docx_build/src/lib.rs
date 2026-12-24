//! Package build lowers HTML input items (internal/docx/html) into
//! WordprocessingML: the one lowering behind every operation that takes
//! `html` (paragraph.insert, and next paragraph.replace, header.set,
//! footer.set and table cells) and behind `create`. It ports docxdriver
//! 0.5.2's html/build.rs and the run construction of commands/typed.rs
//! (insert_plain_pieces) and segments.rs (insert_ins_pieces_at), with
//! their bugs fixed rather than copied.
//!
//! Everything is emitted through the edit core's placed inserts: new
//! elements are parsed detached and placed with Handle.PlaceAt (runs,
//! hyperlinks, fields, equations in the order the content gives) or
//! Handle.PlaceNew (paragraph properties, where the schema puts them), and
//! run properties go in through Handle.EnsureIn, so they stand in the
//! schema's declaration order (the order Word writes) whatever order the
//! HTML gave them in. Nothing here mutates a tree directly.
//!
//! Content that carries an existing identity is never rebuilt: an
//! equation sent back with its data-ref keeps its original bytes (the
//! Resolver gives them), and only new equations are converted from LaTeX,
//! with the run formatting template of Options.EquationRunProperties.
//!
//! The package authors no revisions. Inline returns the placed content
//! with the groups of siblings one w:ins may wrap, and a tracking
//! operation hands those to its Reviser.
#![forbid(unsafe_code)]

mod blocks;
mod check;
mod errors;
mod hyphens;
mod identity;
mod images;
mod inline;
mod lengths;
mod link;
mod list_join;
mod list_plan;
mod lists;
mod notes;
mod para;
mod parts;
mod read_notes;
mod rpr;
mod seed;
mod shared;
mod style;
mod table;
mod table_css;
mod table_css_refused;
mod table_place;
mod table_properties;
mod word_styles;

pub use blocks::*;
pub use check::*;
pub use errors::*;
pub use hyphens::*;
pub use identity::*;
pub use images::*;
pub use inline::*;
pub use lengths::*;
pub use link::*;
pub(crate) use list_join::*;
pub use list_plan::*;
pub use lists::*;
pub use notes::*;
pub use para::*;
pub use parts::*;
pub use read_notes::*;
pub(crate) use rpr::*;
pub use seed::*;
pub use shared::*;
pub use style::*;
pub use table::*;
pub use table_css::*;
pub(crate) use table_css_refused::*;
pub use table_place::*;
pub use table_properties::*;
pub use word_styles::*;
