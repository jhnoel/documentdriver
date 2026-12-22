//! Package emit writes the XML of the things the writes create: a
//! master-less 2-D shape (rect, ellipse, polyline, curve), a master-less straight
//! connector with its Connect rows, a Text element with its Character
//! and Paragraph rows, a page entry and an empty page. Every function is
//! pure (values in, bytes out) and escapes through xmlscan; the forms
//! are those of the Visio-authored corpus files (docs/vsdx-design.md,
//! Create). The writes insert the bytes through the edit layer; create's
//! template uses the page forms.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod connector;
mod emit;
mod page;
mod path;
mod text;
mod text_rows;

pub use connector::*;
pub use emit::*;
pub use page::*;
pub use path::*;
pub use text::*;
pub use text_rows::*;
