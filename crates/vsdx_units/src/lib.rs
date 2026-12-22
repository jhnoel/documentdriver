//! Package units holds the numeric literal of a ShapeSheet formula and
//! its unit table: where a number's digits end and how a unit converts
//! to internal units. The formula lexer and evaluator use it, and so
//! can packages the formula package's own tests import (inherit, for a
//! THEMEVAL default), which could not import formula itself.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod units;

pub use units::*;
