use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// version is the release this binary is built as. A release build sets it
/// with -ldflags "-X main.version=..." (tools/release); a plain build is
/// 0.0.0.
pub(crate) static VERSION: &'static str = "0.0.0";

/// gcPercent is the GC target the program runs with unless GOGC is set: a
/// command's heap is one or two parsed parts that live to its end, so
/// collecting at half the default growth keeps peak RSS about 15% lower
/// (docx apply at 20,000 paragraphs: 346 MB -> 289 MB, for about 4% more
/// time; pptx read of a 5,000-shape slide: 63 MB -> 53 MB, time within
/// noise). The program runs beside many parallel agents, so memory
/// outranks a few percent of time. docs/design.md (Scaling and memory
/// budget) has the measurements.
pub(crate) const GC_PERCENT: i64 = 50;

/// main runs the program and exits with its code.
pub(crate) fn main() {
    todo!()
}

/// program returns the program: its four formats and how a document's
/// format is recognised.
pub(crate) fn program() -> cli::Program {
    todo!()
}

/// recognise is opc.Recognise with its failures as the contract's errors:
/// a file that cannot be read is io, one that is not a usable package is
/// invalid_document, as every format gives it, and a usable one whose
/// format cannot be stated is usage, because the remedy is on the command
/// line.
pub(crate) fn recognise(path: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}
