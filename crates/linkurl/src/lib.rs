//! Package linkurl is the one rule, shared by all four tools, for the
//! hyperlink targets a plan may newly write (rulings F3, owner decision
//! 2026-12-15): a URL whose scheme is http, https, mailto or tel. A
//! target with any other scheme (javascript:, data:, file:, vbscript:,
//! ...) or with no scheme at all (a relative path, a drive path C:\...,
//! a UNC path \\server\...) is refused, as is one with a control
//! character. The rule judges new values only: a stored target outside
//! it is shown as stored and kept when sent back (rulings R4), which
//! each tool decides from its own target.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod linkurl;

pub use linkurl::*;
