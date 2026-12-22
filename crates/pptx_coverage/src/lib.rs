//! Package coverage measures what the tool covers of what a diagram edit
//! can touch. The universe is every element and attribute path reachable
//! from the design's object kinds and the slide-level context the read
//! model reads, generated from the pinned ECMA-376 transitional schemas
//! (GenerateUniverse). The registry (Claims) declares, reader by reader and
//! codec by codec, which paths each one honours; tests in this package
//! check every declaration against the read model and the plan operations
//! on fixtures, and fail on a declaration the code does not honour. Build
//! joins universe, registry, operation matrix and corpus counts into the
//! report that tools/coverage writes to eval/coverage.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod claims;
mod corpus;
mod ops;
mod registry;
mod report;
mod universe;
mod xsd;

pub use claims::*;
pub use corpus::*;
pub use ops::*;
pub use registry::*;
pub use report::*;
pub use universe::*;
pub use xsd::*;
