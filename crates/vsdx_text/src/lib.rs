//! Package text maps Visio text to the HTML of the contract's text
//! markup, the pptx grammar's subset (docs/vsdx-design.md, decision f).
//! A Text element is mixed content: characters, with cp, pp and tp
//! markers that start a character, paragraph or tab run (by the IX of a
//! Character, Paragraph or Tabs row) and fld elements whose content is a
//! field's cached text. A line feed (\n) terminates a paragraph: a
//! trailing \n adds no empty paragraph, so "A\n" is one paragraph "A"
//! and "A\n\n" is "A" then an empty one (257 of the 285 page Text
//! elements of the corpus, and 95 of 144 master ones, end in \n).
//! U+2028 (\u2028) is a line break inside a paragraph. Parse and Plain
//! are pure over the tree; Render is pure over Body and the resolved row
//! formats.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod html;
mod input;
mod renumber;
mod text;

pub use html::*;
pub use input::*;
pub use renumber::*;
pub use text::*;
