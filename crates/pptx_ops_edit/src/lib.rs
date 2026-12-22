//! Package edit is the pptx write layer under operations, on the
//! format-neutral edit core (internal/ooxml/edit): it resolves slide
//! addresses to objects and their mc:AlternateContent branches, hands out
//! Handles (the core's, the only mutators operation code uses), places
//! objects, and verifies at commit, through the core and the slide units,
//! that nothing outside the declared write set changed. It mutates no tree
//! itself and never sees the read model.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod copies;
mod handle;
mod links;
mod notes;
mod props;
mod raw;
mod ref_;
mod schema;
mod schema_values;
mod slides;
mod table;
mod table_shape;
mod verify;
mod workspace;
mod writeset;

pub use copies::*;
pub use handle::*;
pub use links::*;
pub use notes::*;
pub use props::*;
pub use raw::*;
pub use ref_::*;
pub use schema::*;
pub use schema_values::*;
pub use slides::*;
pub use table::*;
pub use table_shape::*;
pub use verify::*;
pub use workspace::*;
pub use writeset::*;
