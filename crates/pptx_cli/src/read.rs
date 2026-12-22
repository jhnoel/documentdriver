use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// readCommand is the grammar and help of pptx read.
pub(crate) fn read_command() -> Rc<cli::Command> {
    todo!()
}

/// openDeck reads the deck file and opens it; base is the hash of its
/// bytes.
pub(crate) fn open_deck(path: &str) -> std::result::Result<(Rc<opc::Package>, Rc<pptx_model::Deck>, String), gostd::Error> {
    todo!()
}

/// readSlide resolves and reads one slide of an open deck.
pub(crate) fn read_slide(d: &Rc<pptx_model::Deck>, slide: &str, flag: &str) -> std::result::Result<Rc<pptx_model::Slide>, gostd::Error> {
    todo!()
}

/// runRead reads slides or one slide from the deck and writes JSON or SVG.
pub(crate) fn run_read(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// xmlCommand is the grammar and help of pptx xml.
pub(crate) fn xml_command() -> Rc<cli::Command> {
    todo!()
}

/// runXML prints the source XML of the addressed object.
pub(crate) fn run_xml(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
