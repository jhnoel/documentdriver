//! Package fonts embeds the outline fonts the Go renderer draws text
//! with, unmodified, under their licences (OFL.txt, LICENSE-DejaVu.txt;
//! provenance in PROVENANCE.md): Carlito (metric-compatible with
//! Calibri), Liberation Sans (Arial) and Liberation Serif (Times New
//! Roman), each regular, bold, italic and bold italic, and DejaVu Sans,
//! the fallback for characters those lack.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod fonts;

pub use fonts::*;
