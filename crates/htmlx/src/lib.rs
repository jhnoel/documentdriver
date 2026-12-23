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

pub(crate) use bufs::*;
pub use css::*;
pub use dump::*;
pub(crate) use h5body::*;
pub use html5::*;
pub use node::*;
pub(crate) use slab::*;
pub use style::*;
pub use tokenizer::*;

#[cfg(test)]
mod css_test;
#[cfg(test)]
mod frozen_test;
#[cfg(test)]
mod html5_test;
#[cfg(test)]
mod large_test;
#[cfg(test)]
mod markup_test;
#[cfg(test)]
mod span_test;
#[cfg(test)]
mod strictmode_test;
#[cfg(test)]
mod style_test;
#[cfg(test)]
mod texttokens_test;
