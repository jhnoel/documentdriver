use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// xmlCommand is the grammar and help of vsdx xml.
pub(crate) fn xml_command() -> Rc<cli::Command> {
    todo!()
}

/// runXML is the xml handler (chunk C1): read.XML, bytes and a newline.
/// An address that is not a shape address (no slash, as pptx xml
/// refuses a bare slide name) is usage; a well-formed shape address
/// that names nothing is read.XML's not_found.
pub(crate) fn run_xml(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// htmlHelp is `vsdx help html` (chunk C1 writes it from the grammar of
/// text.Render; docs/contract.md, section 7).
pub(crate) fn html_help() -> String {
    todo!()
}
