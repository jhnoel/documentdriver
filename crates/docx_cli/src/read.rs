use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

pub(crate) static VIEWS: &'static [&'static str] = &["markup", "final", "original"];

/// readCommand is the grammar and help of docx read.
pub(crate) fn read_command() -> Rc<cli::Command> {
    todo!()
}

/// findCommand is the grammar and help of docx find.
pub(crate) fn find_command() -> Rc<cli::Command> {
    todo!()
}

/// readFile reads the document at the path the caller gave.
pub(crate) fn read_file(path: &str) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// writeResult encodes a read result as JSON and writes it to stdout.
pub(crate) fn write_result(p: &cli::Parsed, stdout: &mut dyn std::io::Write, res: &docx_read::ReadResult) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// runRead reads the named document and writes its JSON result.
pub(crate) fn run_read(p: &cli::Parsed, stdout: &mut dyn std::io::Write, opt: &docx_read::Options) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// runFind searches the named document for paragraphs containing the query and writes JSON.
pub(crate) fn run_find(p: &cli::Parsed, stdout: &mut dyn std::io::Write, opt: &docx_read::Options) -> std::result::Result<(), gostd::Error> {
    todo!()
}
