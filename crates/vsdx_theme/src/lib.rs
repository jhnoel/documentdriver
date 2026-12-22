//! Package theme reads a Visio theme part (MS-VSDX 2.3.3.11: a DrawingML
//! a:theme with Visio's vt: extensions, MS-VSDX 2.3.4.2) and evaluates
//! the bare THEMEVAL() of the cells read shows (MS-VSDX 2.5.3.160) for
//! the subset whose rule is derived in docs/vsdx-design.md ("Theme
//! resolution"): fill, line and text colours, line weight, fill and line
//! patterns from the DrawingML fill and line kinds, and the Latin face
//! when the theme's major and minor faces agree. Anything else is an
//! error naming why, never a default. The part is parsed into a tree the
//! tokenizer built (its depth is capped), and every walk here is a loop
//! over one element's children.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod colour;
mod theme;
mod value;

pub use colour::*;
pub use theme::*;
pub use value::*;
