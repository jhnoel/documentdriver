use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// renderCommand is the grammar and help of pptx render.
pub(crate) fn render_command() -> Rc<cli::Command> {
    todo!()
}

/// runRender rasterises one slide to a PNG and writes the JSON result.
pub(crate) fn run_render(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
