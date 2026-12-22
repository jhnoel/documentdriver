//! Package htmlx is the shared HTML front end of the pptx and docx tools: a
//! tokenizer and tree builder for the HTML their text inputs accept. It
//! knows nothing about either format; each keeps its own lowering.
//!
//! ParseHTML parses HTML5 syntax (see html5.go). Its strict mode is the
//! agent contract's input policy (docs/contract.md, section 7): only the
//! repairs that cannot change meaning are applied, and what the lenient
//! builder would ignore or invent is refused. pptx text uses strict mode;
//! docx input runs the lenient mode that mirrors docxdriver 0.5.2 until
//! its recorded differences are listed.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod bufs;
mod css;
mod doctype;
mod dump;
mod h5body;
mod html5;
mod node;
mod slab;
mod style;
mod tokenizer;

pub use bufs::*;
pub use css::*;
pub use doctype::*;
pub use dump::*;
pub use h5body::*;
pub use html5::*;
pub use node::*;
pub use slab::*;
pub use style::*;
pub use tokenizer::*;
