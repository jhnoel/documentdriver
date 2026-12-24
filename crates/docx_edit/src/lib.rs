//! Package edit is the docx edit layer over the shared edit core
//! (internal/ooxml/edit): the WordprocessingML format the core needs
//! (namespace families, the units the commit-time verifier compares, the
//! schema type of an element, the units a path may not step into), and
//! the docx workspace operations and the revision core build on.
//!
//! Units divide a part with stories for plan.Verify: the body, every
//! paragraph, table, row and cell, every section (w:sectPr, except the
//! previous properties inside w:sectPrChange), block-, row- and cell-level
//! content controls with their content, and the part roots of the main
//! document, headers and footers. A target unit may change its own content
//! (its runs, its properties), a container unit its list of child units;
//! everything else in a changed part stays byte for byte.
//!
//! Like the pptx layer, this package never mutates a tree itself: every
//! change goes through the core's Handle, its structural verbs and unit
//! placement (enforced by internal/archtest).
#![forbid(unsafe_code)]

mod alloc;
mod comment_splits;
mod comment_thread;
mod comments;
mod cursor;
mod dangling;
mod format;
mod implied;
mod join;
mod names;
mod notes;
mod notes_unused;
mod paraid;
mod parts;
mod rangemarkers;
mod registry;
mod settings;
mod story_copy;
mod story_gone;
mod strict;
mod units;
mod unreadable;
mod unused;
mod workspace;
#[cfg(test)]
mod ws_test;

pub(crate) use alloc::*;
pub use comment_splits::*;
pub use comment_thread::*;
pub use comments::*;
pub use dangling::*;
pub use format::*;
pub use join::*;
pub use names::*;
pub(crate) use notes_unused::*;
pub(crate) use paraid::*;
pub(crate) use rangemarkers::*;
pub use registry::*;
pub use story_copy::*;
pub use units::*;
pub use unreadable::*;
pub use workspace::*;
