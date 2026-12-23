//! Package html is the HTML input side of the docx tool, ported from
//! docxdriver 0.5.2 (crates/docxdriver-core/src/html input.rs and parse.rs):
//! ParseFragment and ParseDocument parse HTML5 with the shared front end
//! (internal/htmlx) and lower the supported subset into dialect items.
//!
//! Errors are written for the agent that reads them; most keep
//! docxdriver's wording.
#![forbid(unsafe_code)]
// Nodes are arena handles compared and hashed by identity.
#![allow(clippy::mutable_key_type)]

mod api_types;
mod document;
mod empty_run_css;
mod equations;
mod indent_chars;
mod input;
mod list_attrs;
mod notes_input;
mod parse;
mod plan_notes;
mod refusals;
mod rust;
mod styles;
mod surface;
mod types;
mod vocabulary;

pub use api_types::*;
pub use document::*;
pub(crate) use empty_run_css::*;
pub use equations::*;
pub use indent_chars::*;
pub use input::*;
pub use list_attrs::*;
pub(crate) use notes_input::*;
pub use parse::*;
pub use plan_notes::*;
pub use refusals::*;
pub(crate) use rust::*;
pub use styles::*;
pub use surface::*;
pub use types::*;
pub use vocabulary::*;
