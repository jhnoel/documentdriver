//! Package doc opens a Visio package: it finds the document part through
//! the package relationships, lists the pages (pages.xml) and masters
//! (masters.xml) in stored order, reads the style sheets and font names
//! of document.xml, and hands out a page's or master's parsed contents.
//! Page contents are parsed with tree.ParseString on the part's original
//! string, never Part.Tree, so a reader that visits pages one at a time
//! holds one page tree at a time (docs/vsdx-design.md, Performance).
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod colors;
mod contents;
mod document;
mod masters;
mod pagebytes;
mod pages;
mod styles;
mod theme;

pub use colors::*;
pub use contents::*;
pub use document::*;
pub use masters::*;
pub use pagebytes::*;
pub use pages::*;
pub use styles::*;
pub use theme::*;
