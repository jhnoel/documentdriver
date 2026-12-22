//! Package edit is the vsdx edit layer (P2, needed by create first): the
//! workspace of a plan transaction over a drawing, resolving addresses
//! to handles on pages, shapes, cells, rows, text and Connect rows
//! through the edit core (internal/ooxml/edit), declaring the write set,
//! allocating shape and page IDs (max+1, across nested shapes) and
//! adding parts (a page, docProps/custom.xml). Child order comes from the
//! corpus-derived table (chunk S3), never a hand-written list.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod delete;
mod duplicate;
mod edit;
mod fielddelete;
mod glue;
mod group;
mod groupanchor;
mod hyperlinks;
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
mod reorder;
mod rowcells;
mod settle;
mod shapeids;
mod text;

pub use delete::*;
pub use duplicate::*;
pub use edit::*;
pub use fielddelete::*;
pub use glue::*;
pub use group::*;
pub use groupanchor::*;
pub use hyperlinks::*;
pub use layers::*;
pub use made::*;
pub use move_::*;
pub use pagedelete::*;
pub use pagereorder::*;
pub use pages::*;
pub use parts::*;
pub use propdelete::*;
pub use props::*;
pub use propshape::*;
pub use recalc::*;
pub use recompute::*;
pub use reorder::*;
pub use rowcells::*;
pub use settle::*;
pub use shapeids::*;
pub use text::*;
