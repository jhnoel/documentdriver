//! Package integrity is the structural lint of a drawing and the gate of
//! the writes (docs/vsdx-design.md, Verification item 6): shape IDs unique
//! per page across nesting, Connects naming shapes that exist, Master,
//! MasterShape and style IDs that resolve, page IDs unique, BackPage
//! resolving, one Override per part and one relationship per (source,
//! target, type), the document content type matching the package kind.
//! As docx's and xlsx's gates, a plan is refused only for a finding it
//! introduces.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod copies;
mod integrity;

pub use copies::*;
pub use integrity::*;
