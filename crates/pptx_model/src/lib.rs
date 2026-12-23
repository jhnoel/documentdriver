//! Package model is the in-memory read model of the DrawingML primitives that
//! diagrams are built from: shape, connector, group, picture, and read-only
//! other objects. It is a projection only and is never serialised back into
//! OOXML.
#![forbid(unsafe_code)]

mod deck;
mod find;
mod layouts;
mod model;
mod notes;
mod open;
mod properties;
mod read;
mod style;
mod table;
mod text;

pub use deck::*;
pub use find::*;
pub use layouts::*;
pub use model::*;
pub use notes::*;
pub use open::*;
pub use read::*;
pub use style::*;
