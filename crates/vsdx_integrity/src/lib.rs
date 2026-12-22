//! Package integrity is the structural lint of a drawing and the gate of
//! the writes (docs/vsdx-design.md, Verification item 6): shape IDs unique
//! per page across nesting, Connects naming shapes that exist, Master,
//! MasterShape and style IDs that resolve, page IDs unique, BackPage
//! resolving, one Override per part and one relationship per (source,
//! target, type), the document content type matching the package kind.
//! As docx's and xlsx's gates, a plan is refused only for a finding it
//! introduces.
#![forbid(unsafe_code)]

mod copies;
mod integrity;

pub use copies::*;
pub use integrity::*;

#[cfg(test)]
#[path = "../../vsdx_doc/src/fixture_test.rs"]
mod fixture_test;
#[cfg(test)]
mod integrity_test;
