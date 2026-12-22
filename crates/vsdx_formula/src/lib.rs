//! Package formula is the ShapeSheet formula work of the writes: in P2 a
//! lossless lexer, the allow-list classifier and the closed evaluator of
//! decision (c) (docs/vsdx-design.md); now the 1-D transform kernel the
//! connector writers need.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod bounds;
mod classify;
mod eval;
mod glueform;
mod lex;
mod oned;
mod sheets;

pub use bounds::*;
pub use classify::*;
pub use eval::*;
pub use glueform::*;
pub use lex::*;
pub use oned::*;
pub use sheets::*;
