//! Package edit is the vsdx edit layer (P2, needed by create first): the
//! workspace of a plan transaction over a drawing, resolving addresses
//! to handles on pages, shapes, cells, rows, text and Connect rows
//! through the edit core (internal/ooxml/edit), declaring the write set,
//! allocating shape and page IDs (max+1, across nested shapes) and
//! adding parts (a page, docProps/custom.xml). Child order comes from the
//! corpus-derived table (chunk S3), never a hand-written list.
#![forbid(unsafe_code)]

mod deadrefs;
mod delete;
mod duplicate;
mod edit;
mod fielddelete;
mod glue;
mod group;
mod groupanchor;
mod hyperlinks;
mod idrefs;
mod layers;
mod made;
mod move_;
mod pagedelete;
mod pagereorder;
mod pages;
mod parts;
mod propdelete;
mod props;
mod propshape;
mod recalc;
mod recompute;
mod refscan;
mod renamerefs;
mod reorder;
mod rowcells;
mod settle;
mod shapeids;
mod styled;
mod text;

pub use deadrefs::*;
pub(crate) use delete::*;
pub use duplicate::*;
pub use edit::*;
pub use glue::*;
pub use group::*;
pub(crate) use groupanchor::*;
pub use hyperlinks::*;
pub(crate) use idrefs::*;
pub use layers::*;
pub use move_::*;
pub(crate) use pagereorder::*;
pub(crate) use pages::*;
pub(crate) use parts::*;
pub use props::*;
pub(crate) use propshape::*;
pub use recalc::*;
pub use recompute::*;
pub(crate) use refscan::*;
pub(crate) use renamerefs::*;
pub use reorder::*;
pub use settle::*;
pub use shapeids::*;
pub use text::*;
