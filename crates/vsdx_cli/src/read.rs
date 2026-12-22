use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// readCommand is the grammar and help of vsdx read.
pub(crate) fn read_command() -> Rc<cli::Command> {
    todo!()
}

/// limitsHelp returns the drawing view's limits (view.Limits) as help
/// lines.
pub(crate) fn limits_help() -> String {
    todo!()
}

/// readInput reads the drawing the caller named, once, and opens it
/// as a package so a file that is not a zip (or trips a package
/// limit) is reported in pptx read's form, opc: <path>: <cause> (the
/// path the caller named), as invalid_document, before the bytes are
/// handed to the read layer (which opens them in memory and would
/// name "(in memory)"). Chunk NW.
pub(crate) fn read_input(path: &str) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// checkPageValue reports a usage error at flag when value is not
/// an address of kind want, with the hint naming the form read
/// lists. A well-formed address of that kind that the drawing lacks
/// stays not_found downstream.
pub(crate) fn check_page_value(value: &str, flag: &str, want: vsdx_vsd::Kind) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// runRead is the read handler (chunk C1): the file read once, cli.Hash
/// for base, read.Document or read.WritePage; --page and --master exclusive
/// (usage); the per-page flags only with one of them (usage, as pptx);
/// --region parsed as pptx parses it; errors mapped as pptx's openDeck
/// and readSlide map them.
pub(crate) fn run_read(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
