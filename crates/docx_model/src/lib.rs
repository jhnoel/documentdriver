//! Package model is the docx read model: the package and its parts, the
//! WordprocessingML helpers the read and edit sides share (paragraphs,
//! runs, revision markers, paragraph identity), and the paragraph segment
//! model. It is a port of docxdriver 0.5.2's package.rs, document.rs and
//! segments.rs (read side only) over internal/opc and internal/ooxml/tree.
//!
//! Element and attribute lookups follow docxdriver's name rules: elements
//! match by local name, a WordprocessingML check also accepts an element in
//! no namespace, and attributes match by local name whatever their prefix.
#![forbid(unsafe_code)]
// Nodes are arena handles compared and hashed by identity.
#![allow(clippy::mutable_key_type)]

mod assets;
mod blocks;
mod document;
mod equations;
mod leaves;
mod measure;
mod mime;
mod numbering;
mod opc_;
mod package;
mod paragraphs;
mod paraid;
mod parse;
mod placeholders;
mod runcontent;
mod runvalues;
mod segments;
mod storyids;
mod strict;
mod styles;
mod textbox;
mod xml;

pub use assets::*;
pub use blocks::*;
pub use document::*;
pub use equations::*;
pub use leaves::*;
pub use measure::*;
pub use mime::*;
pub use numbering::*;
pub use opc::Input;
pub use package::*;
pub use paragraphs::*;
pub use paraid::*;
pub use parse::*;
pub use placeholders::*;
pub use runcontent::*;
pub use runvalues::*;
pub use segments::*;
pub use storyids::*;
pub use strict::*;
pub use styles::*;
pub use textbox::*;
pub use xml::*;
