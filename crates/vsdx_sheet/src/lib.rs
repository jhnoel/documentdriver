//! Package sheet is the ShapeSheet of one shape, page sheet, master
//! shape or style sheet as stored: its direct Cell children and its
//! Sections, Rows and their Cells, indexed by Key in one walk of the
//! element's own children (never a nested Shapes). It holds node
//! pointers into the part's tree and copies no bytes. It does not
//! inherit: that is package inherit.
#![forbid(unsafe_code)]

mod key;
mod sheet;
mod without;

pub use key::*;
pub use sheet::*;
