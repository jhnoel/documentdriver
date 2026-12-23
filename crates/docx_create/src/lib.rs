//! Package create builds a new document from document HTML (the contract's
//! create): an authored blank template (template.go) whose body the build
//! lowering fills, gated by integrity.GateCreated, so a created file has no
//! fault at all.
//!
//! Scope: paragraphs, headings (h1-h6, a <p class> naming a template
//! style), inline content (formatted runs, links, breaks, tabs,
//! equations, page-number and page-count fields), tables (build's table
//! lowering: spans, nested tables, the style read writes for a table, row
//! or cell), lists (each <ol>/<ul> a numbering definition of its own, or
//! one per data-list, planned by build.Lists.Plan),
//! sections (<section/>, first-page) and their headers and footers
//! (default, first, even), and images (data: URLs of PNG, JPEG or GIF,
//! one media part per distinct image), and footnotes and endnotes in the
//! body (build.Notes, with the template's styles of a kind added to the
//! document with its first note of the kind): <footnote>, <endnote> and
//! read's notes markup (notes.go). read's whole-document markup is
//! accepted unchanged. Notes in headers, footers or inside a note are
//! refused with invalid_operation naming the element.
#![forbid(unsafe_code)]

mod create;
mod images;
mod notes;
mod scope;
mod template;

pub use create::*;
pub(crate) use images::*;
pub(crate) use notes::*;
pub use scope::*;
pub(crate) use template::*;
pub use template::{BLANK_PARAGRAPH, blank};

#[cfg(test)]
mod laws_test;
#[cfg(test)]
mod scaling_test;
