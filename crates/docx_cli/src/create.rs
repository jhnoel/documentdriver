use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// createCommand is the grammar and help of docx create.
pub(crate) fn create_command() -> Rc<cli::Command> {
    todo!()
}

/// runCreate builds a new document from HTML and writes the JSON result.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
