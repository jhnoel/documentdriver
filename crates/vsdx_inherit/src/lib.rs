//! Package inherit resolves a shape's effective cells: the shape's own
//! sheet, then its master shape's, then the style sheets of the cell's
//! category (line, fill, text) up their parent chain, as Visio does
//! (format notes section 2; docs/vsdx-design.md, decision a). Every
//! result says where it came from. Nothing is defaulted: a cell no
//! sheet stores is absent.
#![forbid(unsafe_code)]

mod hyperlinks;
mod layers;
mod resolver;
mod rows;
mod shape_of;
mod styles;
mod text;
mod theme;
mod themeval;

pub use hyperlinks::*;
pub use layers::*;
pub use resolver::*;
pub use rows::*;
pub use shape_of::*;
pub(crate) use styles::*;
pub use theme::*;

#[cfg(test)]
mod inherit_test;
