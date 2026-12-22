use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// mediaCommand is the grammar and help of vsdx media.
pub(crate) fn media_command() -> Rc<cli::Command> {
    todo!()
}

/// runMedia is the media handler: the part is streamed into a
/// temporary file next to -o, renamed into place once complete, so a
/// failed extraction leaves no partial file.
pub(crate) fn run_media(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
