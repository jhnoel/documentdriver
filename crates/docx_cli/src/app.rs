use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// options are the read options the CLI runs with: equations as LaTeX.
pub(crate) fn options() -> docx_read::Options {
    todo!()
}

/// App returns the docx application, released as version.
pub fn app(version: &str) -> Rc<cli::App> {
    todo!()
}

/// schemaHelp is `docx help schema`: the plan JSON Schema
/// (docs/docx-plan.schema.json, generated from the operation table).
pub(crate) fn schema_help() -> String {
    todo!()
}
