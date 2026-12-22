//! Package view is the docx HTML projection: the document read surface of
//! docxdriver 0.5.2 (html/render.rs, surface.rs, ctx.rs, styles.rs,
//! chrome.rs, compact.rs and assets.rs), rendered as a view over the read
//! model (internal/docx/model). The output is byte for byte docxdriver's:
//! one block element per line, fixed attribute order and entity choices,
//! data-* identities.
//!
//! The final and original views render what accept-all and reject-all
//! leave: a private copy of the main document and its headers and footers
//! is settled (internal/docx/settle) and rendered under the source's
//! paragraph addresses.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod affected;
mod affected_notes;
mod agent;
mod chosen;
mod chrome;
mod compact;
mod ctx;
mod emit;
mod fieldinstr;
mod format;
mod hidden;
mod indent;
mod measure;
mod media;
mod render;
mod resolved;
mod revnumbers;
mod run_content;
mod settled;
mod shownnotes;
mod story_refs;
mod storyids;
mod styles;
mod surface;
mod tables;
mod view;

pub use affected::*;
pub use affected_notes::*;
pub use agent::*;
pub use chosen::*;
pub use chrome::*;
pub use compact::*;
pub use ctx::*;
pub use emit::*;
pub use fieldinstr::*;
pub use format::*;
pub use hidden::*;
pub use indent::*;
pub use measure::*;
pub use media::*;
pub use render::*;
pub use resolved::*;
pub use revnumbers::*;
pub use run_content::*;
pub use settled::*;
pub use shownnotes::*;
pub use story_refs::*;
pub use storyids::*;
pub use styles::*;
pub use surface::*;
pub use tables::*;
pub use view::*;
