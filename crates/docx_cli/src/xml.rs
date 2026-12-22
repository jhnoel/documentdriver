use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// xmlCommand is the grammar and help of docx xml.
pub(crate) fn xml_command() -> Rc<cli::Command> {
    todo!()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct PartEntry {
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "content_type")]
    pub content_type: String,
    #[tag(json = "size")]
    pub size: i64,
}

/// runXML lists the parts, or prints a part's or a paragraph's source XML.
pub(crate) fn run_xml(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// listParts writes the package's parts, in zip order.
pub(crate) fn list_parts(p: &cli::Parsed, pkg: &Rc<opc::Package>, input: &[u8], stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// partBytes reads one part's bytes.
pub(crate) fn part_bytes(pkg: &Rc<opc::Package>, name: &str) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}
