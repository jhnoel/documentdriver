//! Package revise is the docx revision core: Settle, the one engine that
//! accepts or rejects tracked changes (for the projection's settled views,
//! revision_settle and direct mode), and the Reviser, which authors an
//! operation's revisions and keeps the ledger direct mode accepts.
#![forbid(unsafe_code)]

mod content;
mod convert;
mod find;
mod links;
mod lists;
mod math;
mod paragraphs;
mod props;
mod reviser;
mod select;
mod settle;
mod text;
mod whole;

pub(crate) use content::*;
pub use convert::*;
pub use find::*;
pub use lists::*;
pub(crate) use math::*;
pub use paragraphs::*;
pub(crate) use props::*;
pub use reviser::*;
pub use select::*;
pub use settle::*;
pub use whole::*;
