//! Package ttf reads TrueType fonts (the glyf outline flavour of
//! OpenType): the character map, advance widths and glyph outlines,
//! enough to lay text out and fill its glyphs. It reads only the tables
//! it needs, checks every offset against the font's bytes, and never
//! panics on a malformed font: a lookup that cannot be satisfied
//! returns glyph 0 (the missing glyph), a zero advance or an error.
//! Hinting, kerning and OpenType layout are not applied.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod ttf;

pub use ttf::*;
