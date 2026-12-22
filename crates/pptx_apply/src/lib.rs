//! Package apply runs a plan against a deck and builds the edit result:
//! the objects the plan changed, re-projected exactly as `pptx read --json`
//! shows them, the ids its aliases were bound to, the hazards the read
//! model finds on the result, and the parts it touched. Writing goes
//! through internal/pptx/ops only; this package reads the result back through
//! the read model, which internal/pptx/ops never sees. The transaction,
//! dry run and result envelope are internal/plan's; this package adds the
//! slide, the units and the read-model hazards (stale-connector,
//! dangling-glue, group-frame) and inset-overflow on the objects it changed.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod apply;
mod copies;
mod table_equations;

pub use apply::*;
pub use copies::*;
pub use table_equations::*;
