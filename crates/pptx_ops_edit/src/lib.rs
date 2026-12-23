//! Package edit is the pptx write layer under operations, on the
//! format-neutral edit core (internal/ooxml/edit): it resolves slide
//! addresses to objects and their mc:AlternateContent branches, hands out
//! Handles (the core's, the only mutators operation code uses), places
//! objects, and verifies at commit, through the core and the slide units,
//! that nothing outside the declared write set changed. It mutates no tree
//! itself and never sees the read model.
#![forbid(unsafe_code)]

mod copies;
mod handle;
mod links;
mod notes;
mod objects;
mod props;
mod raw;
mod ref_;
mod schema;
mod schema_values;
mod slides;
mod table;
mod table_shape;
mod table_size;
mod texts;
mod timing;
mod verify;
mod workspace;
mod writeset;

#[cfg(test)]
mod tests;

pub use handle::*;
pub use links::*;
pub use objects::*;
pub use props::*;
pub use ref_::*;
pub use schema::*;
pub use schema_values::*;
pub use slides::*;
pub use table::*;
pub use table_shape::*;
pub use table_size::*;
pub use texts::*;
pub use verify::*;
pub use workspace::*;
