//! Package read builds the vsdx read, find and xml results
//! (docs/vsdx-contract-draft.md, sections 4 and 8) from the read model.
//! Results are structs marshalled by cli.Marshal; lists are never nil.
#![forbid(unsafe_code)]

mod exist;
mod find;
mod locate;
mod media;
mod page;
mod read;
mod svg;
mod write;

pub use exist::*;
pub use find::*;
pub use locate::*;
pub use media::*;
pub use page::*;
pub use read::*;
pub use svg::*;
pub use write::*;
