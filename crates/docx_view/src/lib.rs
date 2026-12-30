//! Package view is the docx HTML projection: the document read surface of
//! docxdriver 0.5.2 (html/render.rs, surface.rs, ctx.rs, styles.rs,
//! chrome.rs, compact.rs and assets.rs), rendered as a view over the read
//! model (docx_model). The output is byte for byte docxdriver's:
//! one block element per line, fixed attribute order and entity choices,
//! data-* identities.
//!
//! The final and original views render what accept-all and reject-all
//! leave: a private copy of the main document and its headers and footers
//! is settled (docx_revise) and rendered under the source's
//! paragraph addresses.
#![forbid(unsafe_code)]
// Nodes are arena handles compared and hashed by identity.
#![allow(clippy::mutable_key_type)]

mod affected;
mod affected_notes;
mod agent;
mod boxes;
mod chosen;
mod chrome;
mod compact;
mod ctx;
mod cut;
mod emit;
mod fieldinstr;
mod format;
mod hidden;
mod indent;
mod layout;
mod measure;
mod media;
mod redundant;
mod render;
mod resolved;
mod revnumbers;
mod run_content;
mod settled;
mod shownnotes;
mod stored;
mod story_refs;
mod storyids;
mod styles;
mod surface;
mod tables;
mod view;

pub use affected::*;
pub(crate) use affected_notes::*;
pub use agent::*;
pub use boxes::*;
pub use chosen::*;
pub use chrome::*;
pub use compact::*;
pub use ctx::*;
pub use cut::*;
pub(crate) use emit::*;
pub(crate) use fieldinstr::*;
pub(crate) use format::*;
pub use hidden::*;
pub(crate) use indent::*;
pub use layout::*;
pub use measure::*;
pub use media::*;
pub(crate) use redundant::*;
pub(crate) use render::*;
pub use render::{row_cells, table_rows};
pub use resolved::*;
pub use revnumbers::*;
pub(crate) use run_content::*;
pub(crate) use settled::*;
pub use shownnotes::*;
pub use stored::*;
pub use story_refs::*;
pub use storyids::*;
pub use styles::*;
pub(crate) use surface::*;
pub use tables::*;
pub use view::*;
